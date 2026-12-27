//! Lightweight zero-dependency CLI flag parser for launch configuration.

use super::render_backend::{QualityPreset, RendererChoice};
use super::renderer::SubcellMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaunchConfig {
    pub renderer: RendererChoice,
    pub quality: QualityPreset,
    pub subcell: SubcellMode,
    pub sync_output: bool,
    pub color_step: u8,
    pub mute: bool,
    pub debug_render: bool,
    pub show_help: bool,
}

impl Default for LaunchConfig {
    fn default() -> Self {
        Self {
            renderer: RendererChoice::Auto,
            quality: QualityPreset::High,
            subcell: SubcellMode::Auto,
            sync_output: true,
            color_step: 1,
            mute: false,
            debug_render: false,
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
    --quality <low|medium|high|ultra> Set presentation quality preset (default: high)
    --subcell <auto|half|quadrant|braille> Select terminal glyph mode (default: auto)
    --color-step <1|2|4|8>            Quantize terminal RGB channels to curb ANSI churn (default: 1)
    --no-sync                         Disable DEC synchronized output (?2026h/?2026l)
    --mute                            Launch without audio output
    --debug-render                    Show backend, quality, and ANSI byte telemetry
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
                "--mute" => cfg.mute = true,
                "--debug-render" => cfg.debug_render = true,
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
            "--mute",
            "--debug-render",
        ])
        .unwrap();
        assert_eq!(cfg.renderer, RendererChoice::Terminal);
        assert_eq!(cfg.quality, QualityPreset::Ultra);
        assert_eq!(cfg.subcell, SubcellMode::Braille);
        assert_eq!(cfg.color_step, 4);
        assert!(!cfg.sync_output);
        assert!(cfg.mute);
        assert!(cfg.debug_render);
        assert!(!cfg.show_help);

        assert!(LaunchConfig::parse(["--renderer", "vulkan"]).is_err());
        assert!(LaunchConfig::parse(["--subcell", "sixel"]).is_err());
        assert!(LaunchConfig::parse(["--color-step", "3"]).is_err());
        assert!(LaunchConfig::parse(["--quality"]).is_err());
        assert!(LaunchConfig::parse(["--bogus"]).is_err());
    }
}
