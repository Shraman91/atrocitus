//! Lightweight zero-dependency CLI flag parser for launch configuration.

use super::render_backend::{GpuPipelineChoice, QualityPreset, RendererChoice};
use super::renderer::SubcellMode;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchConfig {
    pub renderer: RendererChoice,
    pub gpu_pipeline: GpuPipelineChoice,
    pub quality: QualityPreset,
    pub subcell: SubcellMode,
    pub sync_output: bool,
    pub color_step: u8,
    pub fullscreen: bool,
    pub vsync: bool,
    pub integer_scale: bool,
    pub crt: bool,
    pub mute: bool,
    pub debug_render: bool,
    pub validate_assets: bool,
    pub mods_dir: Option<PathBuf>,
    pub show_help: bool,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            renderer: RendererChoice::Auto,
            gpu_pipeline: GpuPipelineChoice::Legacy,
            quality: QualityPreset::High,
            subcell: SubcellMode::Auto,
            sync_output: true,
            color_step: 1,
            fullscreen: false,
            vsync: true,
            integer_scale: false,
            crt: false,
            mute: false,
            debug_render: false,
            validate_assets: false,
            mods_dir: None,
            show_help: false,
        }
    }
}

impl LaunchConfig {
    pub const USAGE: &'static str = "\
Atrocitus — Dark-Fantasy Dual-Layer Action RPG

USAGE:
    atrocitus [OPTIONS]

OPTIONS:
    --renderer <terminal|gpu|auto>    Select rendering backend (default: auto)
    --gpu-pipeline <legacy|native>  Select GPU world pipeline (default: legacy)
    --quality <low|medium|high|ultra> Set presentation quality preset (default: high)
    --subcell <auto|half|quadrant|braille> Select terminal glyph mode (default: auto)
    --color-step <1|2|4|8>            Quantize terminal RGB channels to curb ANSI churn (default: 1)
    --no-sync                         Disable DEC synchronized output (?2026h/?2026l)
    --fullscreen                      Launch GPU window in borderless fullscreen (--features gpu)
    --no-vsync                        Disable VSync in GPU mode (--features gpu)
    --integer-scale                   Snap GPU viewport to whole-pixel scale (--features gpu)
    --crt                             Enable subtle CRT scanlines in GPU mode (--features gpu)
    --mute                            Launch without audio output
    --debug-render                    Show backend, quality, and profiler overlay
    --validate-assets                 Validate bundled mantle art and atlas budget
    --mods-dir <path>                 Load validated data-only mods from directory
    -h, --help                        Show this help message and exit";

    pub fn from_env() -> Result<Self, String> {
        Self::parse(std::env::args().skip(1))
    }

    pub fn parse<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut cfg = Self::default();
        let mut iter = args.into_iter().map(Into::into);
        while let Some(arg) = iter.next() {
            match arg.as_str() {
                "--renderer" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "missing value for --renderer (expected terminal, gpu, or auto)".to_string())?;
                    cfg.renderer = match val.as_str() {
                        "terminal" => RendererChoice::Terminal,
                        "gpu" => RendererChoice::Gpu,
                        "auto" => RendererChoice::Auto,
                        other => {
                            return Err(format!(
                                "invalid --renderer value '{other}' (expected terminal, gpu, or auto)"
                            ));
                        }
                    };
                }
                "--quality" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "missing value for --quality (expected low, medium, high, or ultra)".to_string())?;
                    cfg.quality = match val.as_str() {
                        "low" => QualityPreset::Low,
                        "medium" => QualityPreset::Medium,
                        "high" => QualityPreset::High,
                        "ultra" => QualityPreset::Ultra,
                        other => {
                            return Err(format!(
                                "invalid --quality value '{other}' (expected low, medium, high, or ultra)"
                            ));
                        }
                    };
                }
                "--gpu-pipeline" => {
                    cfg.gpu_pipeline = match iter.next().as_deref() {
                        Some("legacy") => GpuPipelineChoice::Legacy,
                        Some("native") => GpuPipelineChoice::Native,
                        Some(value) => {
                            return Err(format!(
                                "invalid --gpu-pipeline value '{value}' (expected legacy or native)"
                            ));
                        }
                        None => {
                            return Err(
                                "missing value for --gpu-pipeline (expected legacy or native)"
                                    .into(),
                            );
                        }
                    };
                }
                "--subcell" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "missing value for --subcell (expected auto, half, quadrant, or braille)".to_string())?;
                    cfg.subcell = match val.as_str() {
                        "auto" => SubcellMode::Auto,
                        "half" => SubcellMode::HalfBlock,
                        "quadrant" => SubcellMode::Quadrant,
                        "braille" => SubcellMode::Braille,
                        other => {
                            return Err(format!(
                                "invalid --subcell value '{other}' (expected auto, half, quadrant, or braille)"
                            ));
                        }
                    };
                }
                "--color-step" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "missing value for --color-step (expected 1, 2, 4, or 8)".to_string())?;
                    cfg.color_step = match val.as_str() {
                        "1" => 1,
                        "2" => 2,
                        "4" => 4,
                        "8" => 8,
                        other => {
                            return Err(format!(
                                "invalid --color-step value '{other}' (expected 1, 2, 4, or 8)"
                            ));
                        }
                    };
                }
                "--no-sync" => cfg.sync_output = false,
                "--fullscreen" => cfg.fullscreen = true,
                "--no-vsync" => cfg.vsync = false,
                "--integer-scale" => cfg.integer_scale = true,
                "--crt" => cfg.crt = true,
                "--mute" => cfg.mute = true,
                "--debug-render" => cfg.debug_render = true,
                "--validate-assets" => cfg.validate_assets = true,
                "--mods-dir" => {
                    let val = iter
                        .next()
                        .ok_or_else(|| "missing value for --mods-dir (expected directory path)".to_string())?;
                    if val.trim().is_empty() {
                        return Err("--mods-dir path must not be empty".into());
                    }
                    cfg.mods_dir = Some(PathBuf::from(val));
                }
                "-h" | "--help" => cfg.show_help = true,
                other => return Err(format!("unknown option '{other}'\n\n{}", Self::USAGE)),
            }
        }
        Ok(cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_supported_cli_flags_and_rejects_invalid_values() {
        let cfg = LaunchConfig::parse([
            "--renderer",
            "terminal",
            "--quality",
            "ultra",
            "--subcell",
            "braille",
            "--color-step",
            "4",
            "--no-sync",
            "--fullscreen",
            "--no-vsync",
            "--integer-scale",
            "--crt",
            "--mute",
            "--debug-render",
            "--mods-dir",
            "mods_fixture",
        ])
        .unwrap();
        assert_eq!(cfg.renderer, RendererChoice::Terminal);
        assert_eq!(cfg.quality, QualityPreset::Ultra);
        assert_eq!(cfg.subcell, SubcellMode::Braille);
        assert_eq!(cfg.color_step, 4);
        assert!(!cfg.sync_output);
        assert!(cfg.fullscreen);
        assert!(!cfg.vsync);
        assert!(cfg.integer_scale);
        assert!(cfg.crt);
        assert!(cfg.mute);
        assert!(cfg.debug_render);
        assert_eq!(cfg.mods_dir, Some(PathBuf::from("mods_fixture")));
        assert!(!cfg.show_help);

        assert!(LaunchConfig::parse(["--mods-dir"]).is_err());

        assert!(LaunchConfig::parse(["--renderer", "vulkan"]).is_err());
        assert_eq!(
            LaunchConfig::parse(["--gpu-pipeline", "native"])
                .unwrap()
                .gpu_pipeline,
            GpuPipelineChoice::Native
        );
        assert_eq!(
            LaunchConfig::default().gpu_pipeline,
            GpuPipelineChoice::Legacy
        );
        assert!(LaunchConfig::parse(["--gpu-pipeline", "other"]).is_err());
        assert!(LaunchConfig::parse(["--gpu-pipeline"]).is_err());
        assert!(LaunchConfig::parse(["--subcell", "sixel"]).is_err());
        assert!(LaunchConfig::parse(["--color-step", "3"]).is_err());
        assert!(LaunchConfig::parse(["--quality"]).is_err());
        assert!(LaunchConfig::parse(["--bogus"]).is_err());
    }
}
