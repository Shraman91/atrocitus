//! Optional native GPU rendering backend powered by `wgpu` + `winit`.
//! Enabled strictly behind `--features gpu` so terminal builds remain GPU-free.

mod device;
#[cfg(feature = "editor-preview")]
pub mod editor;
pub mod glyph_atlas;
mod input_winit;
mod native;
mod native_lighting;
mod native_local_shadows;
mod native_mesh;
mod native_shadow;
#[cfg(test)]
mod native_tests;
mod pipeline;
#[cfg(any(test, feature = "editor-preview"))]
mod readback;
mod timestamps;
pub mod viewport;
mod window;
mod world_atlas;

use super::render_backend::GpuPipelineChoice;

pub use device::probe_gpu_adapter;
#[cfg(test)]
pub(crate) use native_tests::capture_victory_fixture;
pub use window::run_gpu_app;

/// Graphics options specific to the native GPU window backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GpuOptions {
    pub pipeline: GpuPipelineChoice,
    pub fullscreen: bool,
    pub vsync: bool,
    pub integer_scale: bool,
    pub crt: bool,
}

impl Default for GpuOptions {
    fn default() -> Self {
        Self {
            pipeline: GpuPipelineChoice::Legacy,
            fullscreen: false,
            vsync: true,
            integer_scale: false,
            crt: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gpu_pipeline_compiles_wgsl_when_adapter_is_available() {
        let instance = wgpu::Instance::default();
        let Ok(adapter) =
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            }))
        else {
            return;
        };
        let Ok((device, queue)) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("atrocitus-test-device"),
                required_features: wgpu::Features::empty(),
                required_limits:
                    wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                memory_hints: wgpu::MemoryHints::Performance,
                trace: wgpu::Trace::Off,
            }))
        else {
            return;
        };
        let _pipeline =
            pipeline::GpuPipeline::new(&device, &queue, wgpu::TextureFormat::Bgra8Unorm);
    }
}
