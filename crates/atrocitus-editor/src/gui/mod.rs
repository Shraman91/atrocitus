mod gallery;
mod layout;

use atrocitus::assets::SpriteBank;
use atrocitus::engine::Framebuffer;
use atrocitus::engine::gpu::editor::{
    EditorRenderer, Guides, PreviewFrame, PreviewStats, RoomPreview, ScenePreview,
};
use atrocitus::engine::gpu::viewport::ViewportRect;
use atrocitus::game::camera::encounter::View;
use atrocitus::game::world::authoring::{RoomCamera, RoomMaterial, TILE_SIZE};
use atrocitus::game::world::{ForestPartConfig, ForestPartId};
use atrocitus::ui::{Rect, UiCanvas};
use atrocitus_editor::EditorSession;
use atrocitus_editor::authoring::{self, Brush, ENEMIES, PROPS, Record, Selection, Tool};
use gallery::{Channel, Gallery};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::window::{Window, WindowId};

pub const COLS: usize = 132;
pub const ROWS: usize = 48;
const W: f32 = COLS as f32;
const H: f32 = (ROWS * 2) as f32;
const SCENE: Rect = Rect::new(22, 5, 72, 41);

#[derive(Clone, Copy)]
enum Action {
    World,
    Assets,
    Open,
    Export,
    Validate,
    Undo,
    Redo,
    Region(ForestPartId),
    Tool(Tool),
    Projection,
    FrameRegion,
    Collision,
    Lights,
    Diagnostics,
    PrevBrush,
    NextBrush,
    Remove,
    Edit,
    Accept,
    Cancel,
    Asset(usize),
    Direction(usize),
    Clip(usize),
    Channel(Channel),
    Layer(usize),
    Frame(usize),
    Step(isize),
    Playback,
    Boxes,
    Pivot,
}

struct Hit {
    rect: Rect,
    action: Action,
}

#[derive(Clone, Copy)]
enum Dialog {
    Open,
    Export,
    Record(Selection),
}

struct TextInput {
    mode: Dialog,
    value: Vec<char>,
    caret: usize,
    select_all: bool,
}

impl TextInput {
    fn new(mode: Dialog, value: String) -> Self {
        let value: Vec<_> = value.chars().collect();
        Self {
            mode,
            caret: value.len(),
            value,
            select_all: false,
        }
    }

    fn insert(&mut self, text: &str) {
        if self.select_all {
            self.value.clear();
            self.caret = 0;
            self.select_all = false;
        }
        let chars: Vec<_> = text
            .chars()
            .filter(|c| !c.is_control() || *c == '\n')
            .collect();
        if self.value.len() + chars.len() <= 16384 {
            let count = chars.len();
            self.value.splice(self.caret..self.caret, chars);
            self.caret += count;
        }
    }

    fn backspace(&mut self) {
        if self.select_all {
            self.insert("");
        } else if self.caret > 0 {
            self.caret -= 1;
            self.value.remove(self.caret);
        }
    }
}

struct Stroke {
    start: (f32, f32),
    end: (f32, f32),
    cells: Vec<(usize, usize)>,
}

impl Stroke {
    fn sample(&mut self, point: (f32, f32)) {
        let distance = (point.0 - self.end.0).hypot(point.1 - self.end.1);
        let steps = (distance / (TILE_SIZE as f32 * 0.5)).ceil().max(1.0) as usize;
        for i in 1..=steps {
            let t = i as f32 / steps as f32;
            let x = self.end.0 + (point.0 - self.end.0) * t;
            let y = self.end.1 + (point.1 - self.end.1) * t;
            let pair = (x as usize / TILE_SIZE, y as usize / TILE_SIZE);
            if !self.cells.contains(&pair) {
                self.cells.push(pair);
            }
        }
        self.end = point;
    }
}

struct Editor {
    session: EditorSession,
    room: ForestPartId,
    preview: RoomPreview,
    bank: SpriteBank,
    camera: RoomCamera,
    perspective: bool,
    guides: Guides,
    tool: Tool,
    brush: Brush,
    selection: Option<Selection>,
    stroke: Option<Stroke>,
    dialog: Option<TextInput>,
    show_assets: bool,
    gallery: Gallery,
    diagnostics: bool,
    message: String,
    dirty: bool,
    discard_pending: bool,
    export_path: PathBuf,
}

impl Editor {
    fn load(path: &Path) -> Result<Self, String> {
        Self::load_with_assets(path, Path::new("assets"))
    }

    fn load_with_assets(path: &Path, assets: &Path) -> Result<Self, String> {
        let session = EditorSession::open(path)?;
        session.validate().map_err(|errors| errors.join("; "))?;
        let part = session.area.parts.first().ok_or("No rooms in this area")?;
        let room = part.id;
        let preview = RoomPreview::new(part)?;
        let camera = part.details.camera.unwrap_or_else(|| fit_camera(part));
        Ok(Self {
            session,
            room,
            preview,
            bank: SpriteBank::build(),
            camera,
            perspective: false,
            guides: Guides {
                selection: None,
                collision: false,
                lights: false,
                brush: None,
            },
            tool: Tool::Select,
            brush: Brush::default(),
            selection: None,
            stroke: None,
            dialog: None,
            show_assets: false,
            gallery: Gallery::new(assets),
            diagnostics: false,
            message: "Click to select | Wheel zoom | Middle-drag pan | Q/E orbit".into(),
            dirty: false,
            discard_pending: false,
            export_path: "forest-edited.ron".into(),
        })
    }

    fn part(&self) -> &ForestPartConfig {
        self.session
            .area
            .get_part(self.room)
            .expect("selected room")
    }

    fn view(&self) -> View {
        let (mut x, mut y) = self.camera.focus;
        if !self.perspective {
            // Center the scene between the two tools panels.
            x += (W * 0.5 - (SCENE.x as f32 + SCENE.w as f32 * 0.5)) / self.camera.zoom;
            y += (H * 0.5 - (SCENE.y * 2 + SCENE.h) as f32) / self.camera.zoom;
        }
        View {
            x,
            y,
            w: W,
            h: H,
            blend: if self.perspective { 0.74 } else { 0.0 },
            yaw: if self.perspective {
                self.camera.yaw
            } else {
                0.0
            },
            lens: self.camera.zoom,
            frame_offset: if self.perspective { -0.09 } else { 0.0 },
            samples: 1.0,
        }
    }

    fn change_room(&mut self, id: ForestPartId) -> Result<(), String> {
        let part = self
            .session
            .area
            .get_part(id)
            .ok_or("Room is unavailable")?;
        let preview = RoomPreview::new(part)?;
        self.camera = part.details.camera.unwrap_or_else(|| fit_camera(part));
        self.room = id;
        self.preview = preview;
        self.selection = None;
        Ok(())
    }

    fn refresh(&mut self) -> Result<(), String> {
        self.preview = RoomPreview::new(self.part())?;
        self.dirty = true;
        self.discard_pending = false;
        Ok(())
    }

    fn ground(&self, point: (f32, f32)) -> Option<(f32, f32)> {
        let (x, y) = self.view().ground(point.0, point.1)?;
        let part = self.part();
        (x >= 0.0
            && y >= 0.0
            && x < part.width as f32
            && y < part.height as f32
            && self.view().w_at(self.view().depth(x, y)) > 0.15)
            .then_some((
                x.round().min(part.width as f32 - 1.0),
                y.round().min(part.height as f32 - 1.0),
            ))
    }

    fn begin(&mut self, point: (f32, f32)) {
        if self.tool == Tool::Select {
            let view = self.view();
            self.selection = authoring::objects(self.part())
                .filter_map(|selection| {
                    let (x, y) = selection.point(self.part())?;
                    if view.w_at(view.depth(x, y)) <= 0.15 {
                        return None;
                    }
                    let (x, y, _) = view.project(x, y);
                    Some((selection, (point.0 - x).hypot(point.1 - y)))
                })
                .filter(|(_, distance)| *distance <= 7.0)
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(selection, _)| selection);
            return;
        }
        if let Some(ground) = self.ground(point) {
            let mut stroke = Stroke {
                start: ground,
                end: ground,
                cells: Vec::new(),
            };
            stroke.sample(ground);
            self.stroke = Some(stroke);
        }
    }

    fn drag(&mut self, point: (f32, f32)) {
        if let Some(ground) = self.ground(point)
            && let Some(stroke) = &mut self.stroke
        {
            if self.tool == Tool::Terrain {
                stroke.sample(ground);
            } else {
                stroke.end = ground;
            }
        }
    }

    fn finish_stroke(&mut self) -> Result<(), String> {
        let Some(stroke) = self.stroke.take() else {
            return Ok(());
        };
        let tool = self.tool;
        let brush = self.brush;
        let camera = self.camera;
        let room = self.room;
        let target = self
            .session
            .area
            .parts
            .iter()
            .filter(|part| part.id != room)
            .find(|part| Some(part.id) == room.next())
            .or_else(|| self.session.area.parts.iter().find(|part| part.id != room))
            .map(|part| (part.id, part.player_spawn));
        let selection = self.session.edit_part(room, |part| {
            if tool == Tool::Terrain {
                return authoring::paint(part, &stroke.cells, brush)
                    .ok_or_else(|| "No tiles selected".into());
            }
            authoring::place(
                part,
                tool,
                stroke.start,
                authoring::rectangle(part, stroke.start, stroke.end),
                brush,
                target,
                camera,
            )
        })?;
        self.selection = Some(selection);
        self.message = format!(
            "{} applied  |  {} undo steps",
            tool.label(),
            self.session.undo_len()
        );
        self.refresh()
    }

    fn accept(&mut self) -> Result<(), String> {
        let Some(input) = &self.dialog else {
            return Ok(());
        };
        let value: String = input.value.iter().collect();
        match input.mode {
            Dialog::Open => {
                if self.dirty && !self.discard_pending {
                    self.discard_pending = true;
                    self.message = "Unsaved edits. Choose Open again to discard them.".into();
                    return Ok(());
                }
                let session = EditorSession::open(Path::new(value.trim()))?;
                session.validate().map_err(|errors| errors.join("; "))?;
                let part = session.area.parts.first().ok_or("No rooms in this area")?;
                let preview = RoomPreview::new(part)?;
                self.room = part.id;
                self.camera = part.details.camera.unwrap_or_else(|| fit_camera(part));
                self.session = session;
                self.preview = preview;
                self.selection = None;
                self.dirty = false;
                self.message = format!("Opened {}", value.trim());
            }
            Dialog::Export => {
                let path = PathBuf::from(value.trim());
                self.session.export_new(&path)?;
                self.message = format!("Exported {}", path.display());
                self.export_path = path;
                self.dirty = false;
            }
            Dialog::Record(selection) => {
                let record: Record = ron::from_str(&value).map_err(|error| error.to_string())?;
                self.session
                    .edit_part(self.room, |part| selection.write(part, record))?;
                self.refresh()?;
                self.message = "Properties applied".into();
            }
        }
        self.dialog = None;
        self.discard_pending = false;
        Ok(())
    }

    fn action(&mut self, action: Action) -> Result<(), String> {
        if self.dialog.is_some() && !matches!(action, Action::Accept | Action::Cancel) {
            return Ok(());
        }
        use Action::*;
        match action {
            World => self.show_assets = false,
            Assets => self.show_assets = true,
            Open => {
                let name = self
                    .session
                    .source_path
                    .as_deref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_default();
                self.dialog = Some(TextInput::new(Dialog::Open, name));
            }
            Export => {
                self.dialog = Some(TextInput::new(
                    Dialog::Export,
                    self.export_path.display().to_string(),
                ))
            }
            Validate => {
                self.session
                    .validate()
                    .map_err(|errors| errors.join("; "))?;
                self.message = "Valid area and gateway links".into();
            }
            Undo | Redo => {
                let changed = if matches!(action, Undo) {
                    self.session.undo()
                } else {
                    self.session.redo()
                };
                if changed {
                    self.selection = None;
                    self.refresh()?;
                    self.message = if matches!(action, Undo) {
                        "Undid edit"
                    } else {
                        "Redid edit"
                    }
                    .into();
                }
            }
            Region(id) => self.change_room(id)?,
            Tool(tool) => {
                self.tool = tool;
                self.stroke = None;
                if matches!(tool, authoring::Tool::Fog) {
                    self.selection = Some(Selection(tool, 0));
                    let record = self
                        .selection
                        .and_then(|selection| selection.read(self.part()))
                        .unwrap_or(Record::Fog(atrocitus::game::world::authoring::RoomFog {
                            color: (91, 116, 143),
                            density: 0.42,
                        }));
                    self.edit_record(Selection(tool, 0), &record)?;
                }
            }
            Projection => {
                self.perspective = !self.perspective;
                if self.perspective {
                    self.camera.zoom = self.camera.zoom.max(0.65);
                }
            }
            FrameRegion => {
                self.camera = self
                    .part()
                    .details
                    .camera
                    .unwrap_or_else(|| fit_camera(self.part()))
            }
            Collision => self.guides.collision = !self.guides.collision,
            Lights => self.guides.lights = !self.guides.lights,
            Diagnostics => self.diagnostics = !self.diagnostics,
            PrevBrush | NextBrush => {
                self.cycle_brush(if matches!(action, PrevBrush) { -1 } else { 1 })
            }
            Remove => {
                if let Some(selection) = self.selection.take() {
                    self.session
                        .edit_part(self.room, |part| selection.remove(part))?;
                    self.refresh()?;
                    self.message = "Removed object".into();
                }
            }
            Edit => {
                if let Some((selection, record)) = self
                    .selection
                    .and_then(|s| s.read(self.part()).map(|r| (s, r)))
                {
                    self.edit_record(selection, &record)?;
                }
            }
            Accept => self.accept()?,
            Cancel => {
                self.dialog = None;
                self.discard_pending = false;
            }
            Asset(i) => self.gallery.change_asset(i),
            Direction(i) => self.gallery.change_direction(i),
            Clip(i) => self.gallery.track(i),
            Channel(mode) => self.gallery.channel = mode,
            Layer(i) => self.gallery.layer = i,
            Frame(i) => self.gallery.step_to(i),
            Step(delta) => self.gallery.step(delta),
            Playback => {
                if !self.gallery.playing
                    && self
                        .gallery
                        .animation()
                        .is_some_and(|clip| self.gallery.frame + 1 == clip.frames.len())
                {
                    self.gallery.step_to(0);
                }
                self.gallery.playing = !self.gallery.playing;
            }
            Boxes => self.gallery.boxes = !self.gallery.boxes,
            Pivot => self.gallery.pivot = !self.gallery.pivot,
        }
        Ok(())
    }

    fn edit_record(&mut self, selection: Selection, record: &Record) -> Result<(), String> {
        let text = ron::ser::to_string_pretty(record, ron::ser::PrettyConfig::default())
            .map_err(|error| error.to_string())?;
        self.dialog = Some(TextInput::new(Dialog::Record(selection), text));
        Ok(())
    }

    fn cycle_brush(&mut self, delta: isize) {
        fn cycle<T: Copy + PartialEq>(options: &[T], value: T, delta: isize) -> T {
            let index = options
                .iter()
                .position(|option| *option == value)
                .unwrap_or(0) as isize;
            options[(index + delta).rem_euclid(options.len() as isize) as usize]
        }
        match self.tool {
            Tool::Prop => self.brush.prop = cycle(&PROPS, self.brush.prop, delta),
            Tool::Enemy => self.brush.enemy = cycle(&ENEMIES, self.brush.enemy, delta),
            Tool::Gateway => self.brush.return_gateway = !self.brush.return_gateway,
            _ => self.brush.material = cycle(&RoomMaterial::ALL, self.brush.material, delta),
        }
    }
}

fn fit_camera(part: &ForestPartConfig) -> RoomCamera {
    RoomCamera {
        focus: (part.width as f32 * 0.5, part.height as f32 * 0.5),
        yaw: 0.0,
        zoom: ((SCENE.w as f32 / part.width as f32).min((SCENE.h * 2) as f32 / part.height as f32)
            * 0.90)
            .clamp(0.03, 4.0),
    }
}

struct Application {
    editor: Editor,
    renderer: Option<EditorRenderer>,
    window: Option<Arc<Window>>,
    ui: UiCanvas,
    asset_buffer: Framebuffer,
    hits: Vec<Hit>,
    point: Option<(f32, f32)>,
    viewport: ViewportRect,
    last_frame: Instant,
    start: Instant,
    modifiers: ModifiersState,
    middle: bool,
    close_armed: bool,
    failed: Option<String>,
}

impl Application {
    fn apply(&mut self, action: Action) {
        if let Err(error) = self.editor.action(action) {
            self.editor.message = error;
        }
    }

    fn render(&mut self) {
        let (Some(window), Some(renderer)) = (&self.window, &mut self.renderer) else {
            return;
        };
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.viewport = ViewportRect::fit(size.width, size.height, W, H, false);
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.1);
        self.last_frame = now;
        if self.editor.show_assets {
            self.editor.gallery.tick(dt);
        }
        self.ui.clear();
        self.hits.clear();
        layout::draw(
            &self.editor,
            renderer.stats(),
            renderer.diagnostic().as_deref(),
            &mut self.ui,
            &mut self.hits,
            self.point,
        );
        let preview = if self.editor.show_assets {
            self.editor.gallery.draw(
                &mut self.asset_buffer,
                SCENE.x + SCENE.w / 2,
                SCENE.y * 2 + 3,
                84,
            );
            PreviewFrame::Asset(&self.asset_buffer)
        } else {
            let editor = &self.editor;
            let part = editor.part();
            let mut guides = editor.guides;
            guides.selection = editor.selection.and_then(|selection| selection.point(part));
            guides.brush = editor
                .stroke
                .as_ref()
                .map(|stroke| authoring::rectangle(part, stroke.start, stroke.end));
            PreviewFrame::Room(ScenePreview {
                room: &editor.preview,
                part,
                bank: &editor.bank,
                view: editor.view(),
                time: (now - self.start).as_secs_f32(),
                guides,
            })
        };
        if let Err(error) = renderer.render(preview, &self.ui, self.viewport) {
            self.editor.message = format!("Preview: {error}");
            self.editor.show_assets = true;
        }
    }

    fn keyboard(&mut self, code: KeyCode, text: Option<&str>) {
        if let Some(input) = &mut self.editor.dialog {
            let command = self.modifiers.control_key() || self.modifiers.super_key();
            match code {
                KeyCode::Escape => self.apply(Action::Cancel),
                KeyCode::Enter if command || !matches!(input.mode, Dialog::Record(_)) => {
                    self.apply(Action::Accept)
                }
                KeyCode::Enter => input.insert("\n"),
                KeyCode::KeyA if command => input.select_all = true,
                KeyCode::Backspace => input.backspace(),
                KeyCode::ArrowLeft => {
                    input.select_all = false;
                    input.caret = input.caret.saturating_sub(1);
                }
                KeyCode::ArrowRight => {
                    input.select_all = false;
                    input.caret = (input.caret + 1).min(input.value.len());
                }
                KeyCode::Home => input.caret = 0,
                KeyCode::End => input.caret = input.value.len(),
                _ if !command => {
                    if let Some(text) = text {
                        input.insert(text);
                    }
                }
                _ => {}
            }
            return;
        }
        let command = self.modifiers.control_key() || self.modifiers.super_key();
        match code {
            KeyCode::KeyZ if command => self.apply(if self.modifiers.shift_key() {
                Action::Redo
            } else {
                Action::Undo
            }),
            KeyCode::KeyY if command => self.apply(Action::Redo),
            KeyCode::KeyS if command => self.apply(Action::Export),
            KeyCode::KeyO if command => self.apply(Action::Open),
            KeyCode::F10 => self.apply(Action::Diagnostics),
            KeyCode::Delete if !self.editor.show_assets => self.apply(Action::Remove),
            KeyCode::Enter if !self.editor.show_assets => self.apply(Action::Edit),
            KeyCode::KeyQ | KeyCode::KeyE if !self.editor.show_assets => {
                self.editor.perspective = true;
                self.editor.camera.zoom = self.editor.camera.zoom.max(0.65);
                let step = if code == KeyCode::KeyQ { -0.16 } else { 0.16 };
                self.editor.camera.yaw =
                    (self.editor.camera.yaw + step).rem_euclid(std::f32::consts::TAU);
            }
            KeyCode::Digit1 => self.apply(Action::World),
            KeyCode::Digit2 => self.apply(Action::Assets),
            KeyCode::Space if self.editor.show_assets => self.apply(Action::Playback),
            KeyCode::ArrowLeft if self.editor.show_assets => self.apply(Action::Step(-1)),
            KeyCode::ArrowRight if self.editor.show_assets => self.apply(Action::Step(1)),
            _ => {}
        }
    }
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attributes = Window::default_attributes()
            .with_title("Atrocitus World Editor")
            .with_inner_size(LogicalSize::new(1320.0, 900.0))
            .with_min_inner_size(LogicalSize::new(920.0, 640.0));
        match event_loop
            .create_window(attributes)
            .map(Arc::new)
            .map_err(|error| error.to_string())
            .and_then(|window| {
                EditorRenderer::new(Arc::clone(&window)).map(|renderer| (window, renderer))
            }) {
            Ok((window, renderer)) => {
                self.window = Some(window);
                self.renderer = Some(renderer);
            }
            Err(error) => {
                self.failed = Some(error);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                if !self.editor.dirty || self.close_armed {
                    event_loop.exit();
                } else {
                    self.close_armed = true;
                    self.editor.message = "Unsaved edits. Close again to discard them.".into();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(renderer) = &mut self.renderer {
                    renderer.resize(size.width, size.height);
                }
            }
            WindowEvent::RedrawRequested => self.render(),
            WindowEvent::ModifiersChanged(state) => self.modifiers = state.state(),
            WindowEvent::KeyboardInput { event, .. } if event.state == ElementState::Pressed => {
                self.close_armed = false;
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.keyboard(code, event.text.as_deref());
                }
            }
            WindowEvent::Focused(false) => {
                self.middle = false;
                self.editor.stroke = None;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let old = self.point;
                let (x, y) = (position.x as f32, position.y as f32);
                self.point = (x >= self.viewport.x
                    && y >= self.viewport.y
                    && x < self.viewport.x + self.viewport.width
                    && y < self.viewport.y + self.viewport.height)
                    .then(|| self.viewport.screen_to_logical(x, y, W, H));
                if let Some(point) = self.point {
                    if self.middle
                        && let Some(old) = old
                    {
                        let view = self.editor.view();
                        if let (Some(was), Some(next)) =
                            (view.ground(old.0, old.1), view.ground(point.0, point.1))
                        {
                            let (w, h) = (
                                self.editor.part().width as f32,
                                self.editor.part().height as f32,
                            );
                            self.editor.camera.focus.0 =
                                (self.editor.camera.focus.0 + was.0 - next.0).clamp(0.0, w);
                            self.editor.camera.focus.1 =
                                (self.editor.camera.focus.1 + was.1 - next.1).clamp(0.0, h);
                        }
                    } else if in_scene(point) {
                        self.editor.drag(point);
                    }
                }
            }
            WindowEvent::CursorLeft { .. } => self.point = None,
            WindowEvent::MouseWheel { delta, .. }
                if self.editor.dialog.is_none()
                    && !self.editor.show_assets
                    && self.point.is_some_and(in_scene) =>
            {
                let scroll = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 80.0,
                };
                self.editor.camera.zoom =
                    (self.editor.camera.zoom * (scroll * 0.14).exp()).clamp(0.03, 4.0);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Middle,
                state,
                ..
            } => {
                self.middle = state == ElementState::Pressed
                    && self.editor.dialog.is_none()
                    && !self.editor.show_assets
                    && self.point.is_some_and(in_scene);
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Pressed,
                ..
            } => {
                self.close_armed = false;
                if let Some(p) = self.point {
                    let hit = self
                        .hits
                        .iter()
                        .rev()
                        .find(|hit| hit.rect.contains(p.0 as i32, (p.1 * 0.5) as i32));
                    if let Some(hit) = hit {
                        self.apply(hit.action);
                    } else if self.editor.dialog.is_none()
                        && !self.editor.show_assets
                        && in_scene(p)
                    {
                        self.editor.begin(p);
                    }
                }
            }
            WindowEvent::MouseInput {
                button: MouseButton::Left,
                state: ElementState::Released,
                ..
            } => {
                if let Err(error) = self.editor.finish_stroke() {
                    self.editor.message = error;
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let interval = Duration::from_millis(33);
        let now = Instant::now();
        let next_frame = self.last_frame + interval;
        if now >= next_frame {
            if let Some(window) = &self.window {
                window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + interval));
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next_frame));
        }
    }
}

fn in_scene(point: (f32, f32)) -> bool {
    SCENE.contains(point.0 as i32, (point.1 * 0.5) as i32)
}

pub fn run(path: &Path) -> Result<(), String> {
    let editor = Editor::load(path)?;
    let event_loop = EventLoop::new().map_err(|error| error.to_string())?;
    let now = Instant::now();
    let mut app = Application {
        editor,
        renderer: None,
        window: None,
        ui: UiCanvas::new(COLS, ROWS),
        asset_buffer: Framebuffer::new(COLS, ROWS * 2),
        hits: Vec::new(),
        point: None,
        viewport: ViewportRect::fit(1320, 900, W, H, false),
        last_frame: now,
        start: now,
        modifiers: ModifiersState::empty(),
        middle: false,
        close_armed: false,
        failed: None,
    };
    event_loop
        .run_app(&mut app)
        .map_err(|error| error.to_string())?;
    app.failed.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use atrocitus::engine::gpu::editor::{PreviewImage, capture_preview};

    #[test]
    fn editor_viewport_edits_and_gallery_capture_use_the_live_layout() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let source = root.join("data/areas/forest.ron");
        let mut editor = Editor::load_with_assets(&source, &root.join("assets")).unwrap();
        let mut ui = UiCanvas::new(COLS, ROWS);
        let mut hits = Vec::new();
        let stats = PreviewStats::default();

        editor.camera.focus = (218.0, 172.0);
        editor.camera.zoom = 0.55;
        let (x, y, _) = editor.view().project(246.0, 186.0);
        assert!(in_scene((x, y)));
        assert_eq!(editor.ground((x, y)), Some((246.0, 186.0)));
        editor.action(Action::Tool(Tool::Terrain)).unwrap();
        editor.brush.material = RoomMaterial::Bronze;
        editor.begin((x, y));
        let (bx, by, _) = editor.view().project(280.0, 205.0);
        editor.drag((bx, by));
        editor.finish_stroke().unwrap();
        assert!(editor.part().details.tiles.len() >= 3);
        assert_eq!(editor.session.undo_len(), 1);
        editor.action(Action::Undo).unwrap();
        assert!(editor.part().details.tiles.is_empty());
        editor.action(Action::Redo).unwrap();
        assert!(!editor.part().details.tiles.is_empty());
        editor
            .session
            .edit_part(editor.room, |part| {
                part.details
                    .geometry
                    .push(atrocitus::game::world::authoring::RoomGeometry {
                        footprint: atrocitus::game::world::authoring::AreaRect {
                            x: 218.0,
                            y: 192.0,
                            width: 14.0,
                            depth: 12.0,
                        },
                        height: 22.0,
                        material: RoomMaterial::Bronze,
                    });
                Ok(())
            })
            .unwrap();
        editor.refresh().unwrap();
        editor.action(Action::Collision).unwrap();
        editor.action(Action::Lights).unwrap();
        editor.action(Action::Diagnostics).unwrap();

        let output = std::env::var_os("ATROCITUS_ASCENSION_EDITOR_CAPTURE_DIR").map(PathBuf::from);
        let check = |image: PreviewImage, name: &str| {
            assert_eq!(image.dimensions(), (1280, 928));
            let colors: std::collections::HashSet<_> =
                image.pixels().step_by(49).map(|pixel| pixel.0).collect();
            assert!(
                colors.len() > 128,
                "{name} has only {} sampled colors",
                colors.len()
            );
            if let Some(ref output) = output {
                std::fs::create_dir_all(output).unwrap();
                image.save(output.join(name)).unwrap();
            }
        };
        for name in ["chapel-orthographic.png", "chapel-perspective.png"] {
            if name == "chapel-perspective.png" {
                editor.action(Action::Projection).unwrap();
                editor.camera.focus = (220.0, 242.0);
                editor.camera.yaw = -0.15;
                let (x, y, _) = editor.view().project(215.0, 220.0);
                assert_eq!(editor.ground((x, y)), Some((215.0, 220.0)));
            }
            ui.clear();
            hits.clear();
            layout::draw(&editor, &stats, None, &mut ui, &mut hits, None);
            assert!(hits.iter().any(|hit| matches!(hit.action, Action::Export)));
            let frame = PreviewFrame::Room(ScenePreview {
                room: &editor.preview,
                part: editor.part(),
                bank: &editor.bank,
                view: editor.view(),
                time: 0.15,
                guides: editor.guides,
            });
            let result = capture_preview(frame, &ui, (1280, 928));
            match result {
                Ok((image, stats)) => {
                    assert!(stats.draws > 0 && stats.mesh_indices > 0 && stats.lights > 0);
                    if output.is_some() {
                        ui.clear();
                        hits.clear();
                        layout::draw(&editor, &stats, None, &mut ui, &mut hits, None);
                        check(capture_preview(frame, &ui, (1280, 928)).unwrap().0, name);
                    } else {
                        check(image, name);
                    }
                }
                Err(error)
                    if error.starts_with("Capture adapter unavailable") && output.is_none() =>
                {
                    eprintln!("{error}");
                    break;
                }
                Err(error) => panic!("{error}"),
            }
        }
        editor.action(Action::Assets).unwrap();
        editor.action(Action::Direction(2)).unwrap();
        editor.action(Action::Clip(4)).unwrap();
        editor.action(Action::Step(1)).unwrap();
        assert_eq!(editor.gallery.animation().unwrap().name, "east_strike");
        assert!(editor.gallery.attack_sample_available());
        editor.action(Action::Layer(2)).unwrap();
        editor.action(Action::Channel(Channel::Normal)).unwrap();
        let mut framebuffer = Framebuffer::new(COLS, ROWS * 2);
        editor
            .gallery
            .draw(&mut framebuffer, SCENE.x + SCENE.w / 2, 13, 84);
        ui.clear();
        hits.clear();
        layout::draw(&editor, &stats, None, &mut ui, &mut hits, None);
        assert!(
            hits.iter()
                .any(|hit| matches!(hit.action, Action::Frame(_)))
        );
        if output.is_some() {
            check(
                capture_preview(PreviewFrame::Asset(&framebuffer), &ui, (1280, 928))
                    .unwrap()
                    .0,
                "mantle-inspector.png",
            );
        }
    }
}
