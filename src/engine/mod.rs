pub mod cli;
pub mod color;
pub mod cursor;
pub mod framebuffer;
#[cfg(feature = "gpu")]
pub mod gpu;
pub mod input;
mod input_platform;
pub mod lighting;
pub mod pathfinding;
pub mod postprocess;
pub mod profiler;
pub mod render_backend;
pub mod renderer;
pub mod terminal;
pub mod text;
pub mod timing;
pub(crate) mod world_ink;
#[cfg(feature = "gpu")]
pub mod world_mesh;
#[cfg(feature = "gpu")]
pub mod world_scene;

pub use color::Color;
pub use cursor::{CursorRenderer, CursorStyle};
pub use framebuffer::Framebuffer;
#[allow(unused_imports)]
pub use input::{InputState, VirtualKey};
#[allow(unused_imports)]
pub use pathfinding::NavGrid;
pub use renderer::DiffRenderer;
pub use terminal::{
    verify_truecolor_support, TerminalCapabilities, TerminalGuard, MIN_TERMINAL_COLS,
    MIN_TERMINAL_ROWS,
};
#[allow(unused_imports)]
pub use text::{FontSize, TextRenderer};
pub use timing::{Time, FIXED_DT_SECS};

pub mod audio;
