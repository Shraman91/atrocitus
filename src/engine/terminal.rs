use crossterm::{
    cursor::{Hide, Show},
    event::{
        DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags,
        PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
    },
    execute,
    terminal::{
        EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode, size,
    },
};
use std::env;
use std::io::{self, Write, stdout};
use std::panic;
use std::sync::atomic::{AtomicBool, Ordering};

pub const MIN_TERMINAL_COLS: u16 = 120;
pub const MIN_TERMINAL_ROWS: u16 = 40;

static TERMINAL_INITIALIZED: AtomicBool = AtomicBool::new(false);

/// Detected terminal emulator capabilities used to configure safe defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TerminalCapabilities {
    pub emulator_name: &'static str,
    pub truecolor: bool,
    pub sync_output: bool,
    pub quadrants: bool,
}

impl TerminalCapabilities {
    pub fn detect() -> Self {
        Self::from_env(|name| env::var(name).ok())
    }

    fn from_env(get: impl Fn(&str) -> Option<String>) -> Self {
        let hint = |name| get(name).unwrap_or_default().to_ascii_lowercase();
        let present = |name| get(name).is_some_and(|value| !value.is_empty());
        let colorterm = hint("COLORTERM");
        let program = hint("TERM_PROGRAM");
        let term = hint("TERM");
        let explicit_truecolor = matches!(colorterm.as_str(), "truecolor" | "24bit");
        let multiplexed = term.starts_with("tmux") || term.starts_with("screen");
        let emulator_name = if program == "vscode" || present("VSCODE_PID") {
            "vscode"
        } else if program == "apple_terminal" {
            "apple-terminal"
        } else if program.contains("wezterm") || present("WEZTERM_EXECUTABLE") {
            "wezterm"
        } else if program == "alacritty"
            || term.contains("alacritty")
            || present("ALACRITTY_LOG")
            || present("ALACRITTY_WINDOW_ID")
        {
            "alacritty"
        } else if program == "ghostty"
            || term.contains("ghostty")
            || present("GHOSTTY_RESOURCES_DIR")
        {
            "ghostty"
        } else if program.contains("iterm") || present("ITERM_SESSION_ID") {
            "iterm2"
        } else if present("WT_SESSION") {
            "windows-terminal"
        } else if term.contains("xterm") || explicit_truecolor {
            "xterm-compatible"
        } else {
            "unknown"
        };

        let known = matches!(
            emulator_name,
            "windows-terminal" | "wezterm" | "alacritty" | "ghostty" | "iterm2" | "vscode"
        );
        let truecolor = known || explicit_truecolor;
        let detailed = truecolor && !multiplexed && emulator_name != "apple-terminal";
        Self {
            emulator_name,
            truecolor,
            sync_output: detailed,
            quadrants: detailed,
        }
    }

    pub fn preferred_subcell(
        self,
        requested: super::renderer::SubcellMode,
    ) -> super::renderer::SubcellMode {
        use super::renderer::SubcellMode;
        match requested {
            SubcellMode::Auto if !self.quadrants => SubcellMode::HalfBlock,
            mode => mode,
        }
    }
}

/// Verifies whether the terminal environment supports 24-bit TrueColor.
pub fn verify_truecolor_support() -> Result<(), String> {
    if TerminalCapabilities::detect().truecolor {
        Ok(())
    } else {
        Err("24-bit TrueColor support was not detected!\n\
            Atrocitus requires a TrueColor terminal for rendering.\n\n\
            How to resolve:\n\
            1. Set the environment variable: set COLORTERM=truecolor (Windows CMD) or $env:COLORTERM=\"truecolor\" (PowerShell)\n\
            2. Run in a modern terminal such as Windows Terminal, WezTerm, Alacritty, or Ghostty.".to_string())
    }
}

/// RAII Guard for managing terminal state, raw mode, alternate screen, and keyboard protocols.
pub struct TerminalGuard {
    _private: (),
}

impl TerminalGuard {
    pub fn init() -> io::Result<Self> {
        // Setup custom panic hook to restore terminal cleanly on unexpected panics
        let default_hook = panic::take_hook();
        panic::set_hook(Box::new(move |panic_info| {
            let _ = Self::restore_terminal();
            default_hook(panic_info);
        }));

        enable_raw_mode()?;
        // A failed write or flush still needs to unwind raw mode.
        TERMINAL_INITIALIZED.store(true, Ordering::SeqCst);
        let guard = TerminalGuard { _private: () };
        let mut out = stdout();
        execute!(out, EnterAlternateScreen, Hide)?;
        let _ = execute!(out, EnableBracketedPaste);
        let _ = execute!(out, EnableMouseCapture, EnableFocusChange);

        // Best-effort enabling Kitty progressive keyboard enhancement (ignored if unsupported)
        let _ = execute!(
            out,
            PushKeyboardEnhancementFlags(
                KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                    | KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
            )
        );
        out.flush()?;

        Ok(guard)
    }

    pub fn get_size() -> io::Result<(u16, u16)> {
        size()
    }

    fn restore_terminal() -> io::Result<()> {
        if TERMINAL_INITIALIZED.swap(false, Ordering::SeqCst) {
            let mut out = stdout();
            let _ = execute!(out, PopKeyboardEnhancementFlags);
            let _ = execute!(out, DisableBracketedPaste);
            let _ = execute!(out, DisableFocusChange, DisableMouseCapture);
            let _ = execute!(out, Show, LeaveAlternateScreen);
            let _ = out.flush();
            let _ = disable_raw_mode();
        }
        Ok(())
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = Self::restore_terminal();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_release_and_focus_loss_clear_held_movement() {
        use crate::engine::input::{InputState, VirtualKey};
        use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
        use std::time::Instant;

        let now = Instant::now();
        let mut input = InputState::new();
        let event = |kind| KeyEvent::new_with_kind(KeyCode::Char('w'), KeyModifiers::NONE, kind);
        input.process_key_event(event(KeyEventKind::Press), now);
        assert!(input.is_held(VirtualKey::W));
        input.process_key_event(event(KeyEventKind::Release), now);
        assert!(input.just_released(VirtualKey::W));
        assert!(!input.is_held(VirtualKey::W));
        input.process_key_event(event(KeyEventKind::Press), now);
        input.clear_all_held();
        assert!(!input.is_held(VirtualKey::W));
    }

    #[test]
    fn terminal_hints_select_safe_defaults_and_preserve_explicit_modes() {
        use super::super::renderer::SubcellMode;
        let detect = |vars: &[(&str, &str)]| {
            TerminalCapabilities::from_env(|key| {
                vars.iter()
                    .find(|(name, _)| *name == key)
                    .map(|(_, value)| (*value).to_owned())
            })
        };
        for (vars, name) in [
            (&[("WT_SESSION", "session")][..], "windows-terminal"),
            (&[("TERM_PROGRAM", "WezTerm")], "wezterm"),
            (&[("TERM", "alacritty")], "alacritty"),
            (&[("TERM", "xterm-ghostty")], "ghostty"),
            (&[("TERM_PROGRAM", "iTerm.app")], "iterm2"),
            (
                &[("TERM_PROGRAM", "vscode"), ("WT_SESSION", "outer")],
                "vscode",
            ),
        ] {
            let caps = detect(vars);
            assert_eq!(caps.emulator_name, name);
            assert!(caps.truecolor && caps.quadrants);
            assert_eq!(caps.preferred_subcell(SubcellMode::Auto), SubcellMode::Auto);
        }
        for vars in [
            &[("TERM", "tmux-256color"), ("COLORTERM", "truecolor")][..],
            &[("TERM_PROGRAM", "Apple_Terminal"), ("COLORTERM", "24bit")],
        ] {
            let caps = detect(vars);
            assert!(caps.truecolor && !caps.sync_output);
            assert_eq!(
                caps.preferred_subcell(SubcellMode::Auto),
                SubcellMode::HalfBlock
            );
            assert_eq!(
                caps.preferred_subcell(SubcellMode::Braille),
                SubcellMode::Braille
            );
        }
        assert!(!detect(&[("TERM", "dumb")]).truecolor);
    }
}
