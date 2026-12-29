//! Native `winit` + `wgpu` window runner sharing the exact fixed-timestep
//! `SceneManager`, `SpriteBank`, `InputState`, audio, and save files with terminal mode.

use super::GpuOptions;
use super::device::GpuContext;
use super::input_winit::{apply_key_event, apply_mouse_button, apply_scroll};
use super::pipeline::GpuPipeline;
use super::viewport::ViewportRect;
use crate::assets::SpriteBank;
use crate::engine::color::Color;
use crate::engine::cursor::{CursorRenderer, CursorStyle};
use crate::engine::framebuffer::Framebuffer;
use crate::engine::input::{InputState, VirtualKey};
use crate::engine::profiler::{FrameProfiler, ProfilerSample};
use crate::engine::render_backend::{QualityPreset, RenderError};
use crate::engine::timing::{FIXED_DT_SECS, Time};
use crate::engine::{self, MIN_TERMINAL_COLS, MIN_TERMINAL_ROWS};
use crate::scenes::{SceneManager, TitleScene};
use crate::ui::UiCanvas;
use std::sync::Arc;
use std::time::Instant;
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{Fullscreen, Window, WindowId};

const LOGICAL_COLS: usize = 160;
const LOGICAL_ROWS: usize = 50;

pub struct GpuApp {
    opts: GpuOptions,
    quality: QualityPreset,
    mute: bool,
    debug_render: bool,
    profiler: FrameProfiler,

    window: Option<Arc<Window>>,
    gpu: Option<GpuContext>,
    pipeline: Option<GpuPipeline>,
    init_error: Option<RenderError>,

    _audio: Option<rodio::MixerDeviceSink>,
    sprite_bank: SpriteBank,
    framebuffer: Framebuffer,
    ui: UiCanvas,
    scene_mgr: SceneManager,
    input: InputState,
    time: Time,
    total_time: f32,
    debug_layout: bool,
    fullscreen: bool,
    last_viewport: ViewportRect,
}

impl GpuApp {
    fn new(opts: GpuOptions, quality: QualityPreset, mute: bool, debug_render: bool) -> Self {
        let cols = LOGICAL_COLS.max(MIN_TERMINAL_COLS as usize);
        let rows = LOGICAL_ROWS.max(MIN_TERMINAL_ROWS as usize);
        let pw = cols;
        let ph = rows * 2;
        let sprite_bank = SpriteBank::build();
        let framebuffer = Framebuffer::new(pw, ph);
        let ui = UiCanvas::new(cols, rows);
        let mut scene_mgr = SceneManager::with_settings(
            Box::new(TitleScene::new()),
            crate::game::settings::UserSettings::load(),
        );
        scene_mgr.set_post_process_config(quality.post_process_config());
        scene_mgr.on_resize(pw, ph);
        let mut input = InputState::new();
        input.set_bindings(&scene_mgr.user_settings().bindings);

        Self {
            opts,
            quality,
            mute,
            debug_render,
            profiler: FrameProfiler::new(),
            window: None,
            gpu: None,
            pipeline: None,
            init_error: None,
            _audio: None,
            sprite_bank,
            framebuffer,
            ui,
            scene_mgr,
            input,
            time: Time::new(),
            total_time: 0.0,
            debug_layout: false,
            fullscreen: opts.fullscreen,
            last_viewport: ViewportRect::fit(1280, 800, pw as f32, ph as f32, opts.integer_scale),
        }
    }

    fn toggle_fullscreen(&mut self) {
        let Some(window) = &self.window else {
            return;
        };
        self.fullscreen = !self.fullscreen;
        if self.fullscreen {
            window.set_fullscreen(Some(Fullscreen::Borderless(None)));
        } else {
            window.set_fullscreen(None);
        }
    }

    fn render_tick(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        let (steps, frame_now) = self.time.update();
        self.input.begin_frame(frame_now);

        if steps > 0 && self.input.just_pressed(VirtualKey::F2) {
            self.debug_layout = !self.debug_layout;
        }
        if steps > 0 && self.input.just_pressed(VirtualKey::F10) {
            self.debug_render = !self.debug_render;
        }

        let update_start = Instant::now();
        for _ in 0..steps {
            self.total_time += FIXED_DT_SECS;
            self.scene_mgr
                .update(FIXED_DT_SECS, &self.input, &self.sprite_bank);
            self.input
                .set_bindings(&self.scene_mgr.user_settings().bindings);
            self.input.consume_edges();
            if self.scene_mgr.is_quitting {
                event_loop.exit();
                return;
            }
        }
        let update_ms = update_start.elapsed().as_secs_f32() * 1000.0;

        if self.scene_mgr.is_quitting {
            event_loop.exit();
            return;
        }

        let render_start = Instant::now();
        self.framebuffer.clear(Color::BLACK);
        self.ui.clear();
        self.scene_mgr
            .render(&mut self.framebuffer, &mut self.ui, &self.sprite_bank);
        if self.debug_layout {
            self.ui.draw_debug_rects();
        }
        CursorRenderer::draw(
            &mut self.framebuffer,
            self.input.mouse_pos.0,
            self.input.mouse_pos.1,
            CursorStyle::Default,
            self.total_time,
            self.input.mouse_ever_detected,
        );
        let render_ms = render_start.elapsed().as_secs_f32() * 1000.0;

        let (Some(gpu), Some(pipeline)) = (&mut self.gpu, &mut self.pipeline) else {
            return;
        };

        if self.debug_render {
            let label = format!("gpu:{}", gpu.backend_label);
            let detail = format!("View: {}x{} (no ANSI)", gpu.config.width, gpu.config.height);
            self.profiler.draw_overlay(
                &mut self.ui,
                &label,
                self.quality.as_str(),
                self.time.current_fps,
                &detail,
            );
        } else if self.debug_layout {
            let hud = format!("{:.0} FPS", self.time.current_fps);
            let col = self.ui.cols.saturating_sub(hud.len() + 2);
            self.ui.print(col, 0, &hud, Color::rgb(130, 145, 175), None);
        }

        let win_w = gpu.config.width;
        let win_h = gpu.config.height;
        self.last_viewport = ViewportRect::fit(
            win_w,
            win_h,
            self.framebuffer.width as f32,
            self.framebuffer.height as f32,
            self.opts.integer_scale,
        );

        let (output, reconfigure_after) = match gpu.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex) => (tex, false),
            wgpu::CurrentSurfaceTexture::Suboptimal(tex) => (tex, true),
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                gpu.reconfigure();
                return;
            }
            wgpu::CurrentSurfaceTexture::Timeout
            | wgpu::CurrentSurfaceTexture::Occluded
            | wgpu::CurrentSurfaceTexture::Validation => return,
        };

        let encode_start = Instant::now();
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        pipeline.render(
            &gpu.device,
            &gpu.queue,
            &view,
            win_w,
            win_h,
            self.last_viewport,
            &self.framebuffer,
            &self.ui,
            self.quality.post_process_config(),
            if self.opts.crt { 0.45 } else { 0.0 },
            self.total_time,
            if self.scene_mgr.user_settings().accessibility.reduced_motion {
                0.0
            } else {
                self.scene_mgr.corruption_intensity()
            },
        );
        gpu.queue.present(output);
        if reconfigure_after {
            gpu.reconfigure();
        }
        let encode_ms = encode_start.elapsed().as_secs_f32() * 1000.0;
        let frame_ms = now.elapsed().as_secs_f32() * 1000.0;
        self.profiler.push(ProfilerSample {
            frame_ms,
            update_ms,
            render_ms,
            encode_ms,
            ansi_bytes: 0,
            cells_changed: 0,
            entities: 0,
            particles: 0,
        });
    }
}

impl ApplicationHandler for GpuApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let attrs = Window::default_attributes()
            .with_title("ATROCITUS")
            .with_inner_size(LogicalSize::new(1280.0, 800.0))
            .with_min_inner_size(LogicalSize::new(720.0, 480.0))
            .with_fullscreen(self.opts.fullscreen.then_some(Fullscreen::Borderless(None)));

        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                self.init_error = Some(RenderError::BackendUnavailable(format!(
                    "failed to create native window: {e}"
                )));
                event_loop.exit();
                return;
            }
        };
        let gpu = match GpuContext::new(Arc::clone(&window), self.opts.vsync) {
            Ok(g) => g,
            Err(e) => {
                self.init_error = Some(e);
                event_loop.exit();
                return;
            }
        };
        let pipeline = GpuPipeline::new(&gpu.device, &gpu.queue, gpu.config.format);
        self._audio = engine::audio::initialize_with_mute(self.mute);
        self.gpu = Some(gpu);
        self.pipeline = Some(pipeline);
        self.window = Some(window);
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if let Some(gpu) = &mut self.gpu {
                    gpu.resize(size.width, size.height);
                }
            }
            WindowEvent::Focused(false) => {
                self.input.clear_all_held();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state.is_pressed()
                    && !event.repeat
                    && event.physical_key == PhysicalKey::Code(KeyCode::F11)
                {
                    self.toggle_fullscreen();
                } else {
                    apply_key_event(&mut self.input, &event, Instant::now());
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let (lx, ly) = self.last_viewport.screen_to_logical(
                    position.x as f32,
                    position.y as f32,
                    self.framebuffer.width as f32,
                    self.framebuffer.height as f32,
                );
                self.input.inject_mouse_move(lx, ly);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                apply_mouse_button(&mut self.input, button, state);
            }
            WindowEvent::MouseWheel { delta, .. } => {
                apply_scroll(&mut self.input, delta);
            }
            WindowEvent::RedrawRequested => {
                self.render_tick(event_loop);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }
}

/// Launches the native `wgpu` + `winit` windowed client.
pub fn run_gpu_app(
    opts: GpuOptions,
    quality: QualityPreset,
    mute: bool,
    debug_render: bool,
) -> Result<(), RenderError> {
    let event_loop = EventLoop::new().map_err(|e| {
        RenderError::BackendUnavailable(format!("failed to create winit event loop: {e}"))
    })?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = GpuApp::new(opts, quality, mute, debug_render);
    event_loop
        .run_app(&mut app)
        .map_err(|e| RenderError::BackendUnavailable(format!("window event loop failed: {e}")))?;
    if let Some(err) = app.init_error {
        return Err(err);
    }
    Ok(())
}
