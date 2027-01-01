//! Shared backend-independent rendering contract, snapshot descriptors,
//! `TerminalBackend`, `HeadlessBackend`, and backend selection helpers.
//!
//! GPU (`wgpu` + `winit`) support lands in Phase 5; requesting `RendererChoice::Gpu`
//! before then reports an explicit `RenderError::BackendUnavailable` error instead
//! of pretending to use a placeholder renderer.

use super::color::Color;
use super::framebuffer::Framebuffer;
use super::renderer::{DiffRenderer, RendererOptions, SubcellMode};
use crate::ui::UiCanvas;
use std::fmt;
use std::io;

/// Terminal and logical pixel dimensions shared across backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub cols: usize,
    pub rows: usize,
    pub pixel_width: usize,
    pub pixel_height: usize,
}

impl Viewport {
    pub const fn from_terminal(cols: usize, rows: usize) -> Self {
        Self {
            cols,
            rows,
            pixel_width: cols,
            pixel_height: rows * 2,
        }
    }

    pub const fn is_valid(&self) -> bool {
        self.cols > 0 && self.rows > 0 && self.pixel_width > 0 && self.pixel_height >= 2
    }
}

/// Requested rendering backend selected via CLI or config.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RendererChoice {
    Terminal,
    Gpu,
    #[default]
    Auto,
}

/// Selects the GPU world presentation path. Unsupported scenes use legacy GPU presentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GpuPipelineChoice {
    #[default]
    Legacy,
    Native,
}

/// Presentation-only quality tier. Never alters simulation, hitboxes, or difficulty.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QualityPreset {
    Low,
    Medium,
    #[default]
    High,
    Ultra,
}

impl QualityPreset {
    /// Select the software sampling grid for the terminal mode actually in use.
    pub const fn terminal_post_process(self, mode: SubcellMode) -> PostProcessConfig {
        let mut config = self.post_process_config();
        config.use_quadrants = match mode {
            SubcellMode::Auto => config.use_quadrants,
            SubcellMode::HalfBlock => false,
            SubcellMode::Quadrant | SubcellMode::Braille => true,
        };
        config
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    pub const fn post_process_config(self) -> PostProcessConfig {
        match self {
            Self::Low => PostProcessConfig {
                use_quadrants: false,
                enable_bloom: false,
                bloom_radius: 0,
                enable_soft_shadows: false,
                enable_rim_light: false,
                enable_dither: false,
                vignette_strength: 0.0,
            },
            Self::Medium => PostProcessConfig {
                use_quadrants: true,
                enable_bloom: false,
                bloom_radius: 0,
                enable_soft_shadows: true,
                enable_rim_light: true,
                enable_dither: true,
                vignette_strength: 0.30,
            },
            Self::High => PostProcessConfig {
                use_quadrants: true,
                enable_bloom: true,
                bloom_radius: 3,
                enable_soft_shadows: true,
                enable_rim_light: true,
                enable_dither: true,
                vignette_strength: 0.38,
            },
            Self::Ultra => PostProcessConfig {
                use_quadrants: true,
                enable_bloom: true,
                bloom_radius: 4,
                enable_soft_shadows: true,
                enable_rim_light: true,
                enable_dither: true,
                vignette_strength: 0.42,
            },
        }
    }
}

/// Feature flags reported by an active rendering backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderCapabilities {
    pub backend_name: &'static str,
    pub supports_quadrants: bool,
    pub supports_truecolor: bool,
    pub supports_bloom: bool,
    pub supports_gpu_shaders: bool,
    pub supports_native_window: bool,
    pub max_fps_target: u32,
}

/// Per-frame presentation statistics reported by `RenderBackend::render`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RenderStats {
    pub backend_name: &'static str,
    pub bytes_encoded: usize,
    pub cells_changed: usize,
    pub sprites_submitted: usize,
    pub lights_submitted: usize,
    pub particles_submitted: usize,
}

/// Errors produced during backend selection, resize, or frame presentation.
#[derive(Debug)]
pub enum RenderError {
    BackendUnavailable(String),
    InvalidViewport(Viewport),
    Io(io::Error),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BackendUnavailable(msg) => write!(f, "renderer unavailable: {msg}"),
            Self::InvalidViewport(vp) => write!(
                f,
                "invalid viewport {}x{} ({}x{} px)",
                vp.cols, vp.rows, vp.pixel_width, vp.pixel_height
            ),
            Self::Io(err) => write!(f, "renderer I/O error: {err}"),
        }
    }
}

impl std::error::Error for RenderError {}

impl From<io::Error> for RenderError {
    fn from(value: io::Error) -> Self {
        Self::Io(value)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CameraSnapshot {
    pub x: f32,
    pub y: f32,
    pub yaw: f32,
    pub blend: f32,
    pub zoom: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpriteInstance {
    pub sprite_id: u32,
    pub x: f32,
    pub y: f32,
    pub depth: f32,
    pub flip_x: bool,
    pub alpha: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightSnapshot {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub intensity: f32,
    pub color: Color,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowSnapshot {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParticleSnapshot {
    pub x: f32,
    pub y: f32,
    pub color: Color,
    pub size: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UiPrimitive {
    Text {
        col: usize,
        row: usize,
        text: String,
        fg: Color,
        bg: Option<Color>,
    },
    Rect {
        col: usize,
        row: usize,
        w: usize,
        h: usize,
        fill: Color,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PostProcessConfig {
    pub use_quadrants: bool,
    pub enable_bloom: bool,
    pub bloom_radius: usize,
    pub enable_soft_shadows: bool,
    pub enable_rim_light: bool,
    pub enable_dither: bool,
    pub vignette_strength: f32,
}

/// Shared render description consumed by terminal, headless, and future GPU backends.
pub struct RenderFrame<'a> {
    pub viewport: Viewport,
    pub quality: QualityPreset,
    pub camera: CameraSnapshot,
    pub post_process: PostProcessConfig,
    pub sprites: &'a [SpriteInstance],
    pub lights: &'a [LightSnapshot],
    pub shadows: &'a [ShadowSnapshot],
    pub particles: &'a [ParticleSnapshot],
    pub ui_primitives: &'a [UiPrimitive],
    pub framebuffer: &'a Framebuffer,
    pub ui: &'a UiCanvas,
}

impl<'a> RenderFrame<'a> {
    pub fn from_dual_layer(
        viewport: Viewport,
        quality: QualityPreset,
        framebuffer: &'a Framebuffer,
        ui: &'a UiCanvas,
    ) -> Self {
        Self {
            viewport,
            quality,
            camera: CameraSnapshot::default(),
            post_process: quality.post_process_config(),
            sprites: &[],
            lights: &[],
            shadows: &[],
            particles: &[],
            ui_primitives: &[],
            framebuffer,
            ui,
        }
    }
}

/// Backend-independent presentation interface.
pub trait RenderBackend {
    fn capabilities(&self) -> RenderCapabilities;
    fn resize(&mut self, viewport: Viewport) -> Result<(), RenderError>;
    fn render(&mut self, frame: &RenderFrame<'_>) -> Result<RenderStats, RenderError>;
    fn force_redraw(&mut self) {}
    fn set_renderer_options(&mut self, _options: RendererOptions) {}
}

fn resolve_options_for_frame(
    base: RendererOptions,
    post_process: PostProcessConfig,
) -> RendererOptions {
    let subcell_mode = match base.subcell_mode {
        SubcellMode::Auto => {
            if post_process.use_quadrants {
                SubcellMode::Quadrant
            } else {
                SubcellMode::HalfBlock
            }
        }
        explicit => explicit,
    };
    RendererOptions {
        subcell_mode,
        ..base
    }
}

/// Native ANSI TrueColor + Unicode quadrant/half-block/Braille terminal backend.
pub struct TerminalBackend {
    renderer: DiffRenderer,
    quality: QualityPreset,
    options: RendererOptions,
}

impl TerminalBackend {
    pub fn new(viewport: Viewport, quality: QualityPreset) -> Result<Self, RenderError> {
        if !viewport.is_valid() {
            return Err(RenderError::InvalidViewport(viewport));
        }
        let options = RendererOptions::default();
        let mut renderer = DiffRenderer::new(viewport.cols, viewport.rows);
        renderer.set_options(resolve_options_for_frame(
            options,
            quality.post_process_config(),
        ));
        Ok(Self {
            renderer,
            quality,
            options,
        })
    }
}

impl RenderBackend for TerminalBackend {
    fn capabilities(&self) -> RenderCapabilities {
        RenderCapabilities {
            backend_name: "terminal",
            supports_quadrants: self.quality.post_process_config().use_quadrants,
            supports_truecolor: true,
            supports_bloom: self.quality.post_process_config().enable_bloom,
            supports_gpu_shaders: false,
            supports_native_window: false,
            max_fps_target: 60,
        }
    }

    fn resize(&mut self, viewport: Viewport) -> Result<(), RenderError> {
        if !viewport.is_valid() {
            return Err(RenderError::InvalidViewport(viewport));
        }
        self.renderer.resize(viewport.cols, viewport.rows);
        Ok(())
    }

    fn render(&mut self, frame: &RenderFrame<'_>) -> Result<RenderStats, RenderError> {
        self.renderer.set_options(resolve_options_for_frame(
            self.options,
            frame.post_process,
        ));
        let summary = self
            .renderer
            .render_with_stats(frame.framebuffer, frame.ui)?;
        Ok(RenderStats {
            backend_name: "terminal",
            bytes_encoded: summary.bytes,
            cells_changed: summary.cells_changed,
            sprites_submitted: frame.sprites.len(),
            lights_submitted: frame.lights.len(),
            particles_submitted: frame.particles.len(),
        })
    }

    fn force_redraw(&mut self) {
        self.renderer.force_redraw();
    }

    fn set_renderer_options(&mut self, options: RendererOptions) {
        self.options = options;
        self.renderer.set_options(resolve_options_for_frame(
            options,
            self.quality.post_process_config(),
        ));
    }
}

/// Non-interactive backend for automated rendering tests and snapshot inspection.
pub struct HeadlessBackend {
    renderer: DiffRenderer,
    viewport: Viewport,
    quality: QualityPreset,
    options: RendererOptions,
    encode_buf: Vec<u8>,
    pub frames_rendered: u64,
    pub last_stats: RenderStats,
}

impl HeadlessBackend {
    pub fn new(viewport: Viewport, quality: QualityPreset) -> Result<Self, RenderError> {
        if !viewport.is_valid() {
            return Err(RenderError::InvalidViewport(viewport));
        }
        let options = RendererOptions::default();
        let mut renderer = DiffRenderer::new(viewport.cols, viewport.rows);
        renderer.set_options(resolve_options_for_frame(
            options,
            quality.post_process_config(),
        ));
        Ok(Self {
            renderer,
            viewport,
            quality,
            options,
            encode_buf: Vec::with_capacity(64 * 1024),
            frames_rendered: 0,
            last_stats: RenderStats::default(),
        })
    }

    pub fn viewport(&self) -> Viewport {
        self.viewport
    }

    pub fn last_encoded_ansi(&self) -> &[u8] {
        &self.encode_buf
    }
}

impl RenderBackend for HeadlessBackend {
    fn capabilities(&self) -> RenderCapabilities {
        RenderCapabilities {
            backend_name: "headless",
            supports_quadrants: self.quality.post_process_config().use_quadrants,
            supports_truecolor: true,
            supports_bloom: self.quality.post_process_config().enable_bloom,
            supports_gpu_shaders: false,
            supports_native_window: false,
            max_fps_target: 60,
        }
    }

    fn resize(&mut self, viewport: Viewport) -> Result<(), RenderError> {
        if !viewport.is_valid() {
            return Err(RenderError::InvalidViewport(viewport));
        }
        self.viewport = viewport;
        self.renderer.resize(viewport.cols, viewport.rows);
        Ok(())
    }

    fn render(&mut self, frame: &RenderFrame<'_>) -> Result<RenderStats, RenderError> {
        self.renderer.set_options(resolve_options_for_frame(
            self.options,
            frame.post_process,
        ));
        self.encode_buf.clear();
        let summary =
            self.renderer
                .encode_to(frame.framebuffer, frame.ui, &mut self.encode_buf)?;
        self.frames_rendered += 1;
        let stats = RenderStats {
            backend_name: "headless",
            bytes_encoded: summary.bytes,
            cells_changed: summary.cells_changed,
            sprites_submitted: frame.sprites.len(),
            lights_submitted: frame.lights.len(),
            particles_submitted: frame.particles.len(),
        };
        self.last_stats = stats;
        Ok(stats)
    }

    fn force_redraw(&mut self) {
        self.renderer.force_redraw();
    }

    fn set_renderer_options(&mut self, options: RendererOptions) {
        self.options = options;
        self.renderer.set_options(resolve_options_for_frame(
            options,
            self.quality.post_process_config(),
        ));
    }
}

fn try_create_gpu_backend(
    _viewport: Viewport,
    _quality: QualityPreset,
) -> Result<Box<dyn RenderBackend>, RenderError> {
    #[cfg(feature = "gpu")]
    {
        Err(RenderError::BackendUnavailable(
            "native GPU backend runs through winit window loop (`run_gpu_app` in src/main.rs)"
                .into(),
        ))
    }
    #[cfg(not(feature = "gpu"))]
    Err(RenderError::BackendUnavailable(
        "this build was compiled without `--features gpu`; rebuild with `cargo build --release --features gpu` or use --renderer terminal".into(),
    ))
}

/// Resolves the requested rendering backend, returning an optional fallback notice
/// when `--renderer auto` falls back cleanly to terminal rendering.
pub fn resolve_backend(
    choice: RendererChoice,
    quality: QualityPreset,
    viewport: Viewport,
) -> Result<(Box<dyn RenderBackend>, Option<String>), RenderError> {
    match choice {
        RendererChoice::Terminal => {
            Ok((Box::new(TerminalBackend::new(viewport, quality)?), None))
        }
        RendererChoice::Gpu => Ok((try_create_gpu_backend(viewport, quality)?, None)),
        RendererChoice::Auto => match try_create_gpu_backend(viewport, quality) {
            Ok(backend) => Ok((backend, None)),
            Err(reason) => Ok((
                Box::new(TerminalBackend::new(viewport, quality)?),
                Some(reason.to_string()),
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_choice_reports_unavailable_and_auto_falls_back_to_terminal() {
        let vp = Viewport::from_terminal(120, 40);
        let err = resolve_backend(RendererChoice::Gpu, QualityPreset::High, vp);
        assert!(matches!(err, Err(RenderError::BackendUnavailable(_))));

        let (backend, notice) =
            resolve_backend(RendererChoice::Auto, QualityPreset::High, vp).unwrap();
        assert_eq!(backend.capabilities().backend_name, "terminal");
        assert!(notice.is_some());
    }

    #[test]
    fn headless_backend_reports_resize_and_zero_change_skip() {
        let vp = Viewport::from_terminal(120, 40);
        let mut backend = HeadlessBackend::new(vp, QualityPreset::High).unwrap();
        assert!(backend.resize(Viewport::from_terminal(160, 50)).is_ok());
        assert!(backend.resize(Viewport::from_terminal(0, 50)).is_err());

        let fb = Framebuffer::new(160, 100);
        let ui = UiCanvas::new(160, 50);
        let frame = RenderFrame::from_dual_layer(
            Viewport::from_terminal(160, 50),
            QualityPreset::High,
            &fb,
            &ui,
        );
        let first = backend.render(&frame).unwrap();
        assert!(first.bytes_encoded > 0 && first.cells_changed > 0);
        let second = backend.render(&frame).unwrap();
        assert_eq!(second.bytes_encoded, 0);
        assert_eq!(second.cells_changed, 0);
    }
}
