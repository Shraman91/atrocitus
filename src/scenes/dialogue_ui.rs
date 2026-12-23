use crate::assets::palette::Palette;
use crate::engine::color::Color;
use crate::ui::canvas::{BorderKind, PanelStyle, UiCell};
use crate::ui::layout::{text_width, Rect};
use crate::ui::UiCanvas;
use unicode_width::UnicodeWidthChar;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanTone {
    Normal,
    Accent,
    Gold,
    Whisper,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StyledWord {
    pub text: String,
    pub tone: SpanTone,
}

pub struct DialogueBoxSpec<'a> {
    pub speaker: &'a str,
    pub epithet: &'a str,
    pub emblem: &'a str,
    pub accent: Color,
    pub raw_line: &'a str,
    pub chars_revealed: usize,
    pub total_chars: usize,
    pub page_index: usize,
    pub page_count: usize,
    pub prompt: &'a str,
    pub time: f32,
    pub border: BorderKind,
}

/// Parses inline dark-fantasy dialogue markup into runs:
/// - `{text}` -> speaker accent highlight (bold)
/// - `~text~` -> golden lore highlight (bold)
/// - `*text*` -> dim whispered stage direction
pub fn parse_spans(raw: &str) -> Vec<(String, SpanTone)> {
    let mut out = Vec::new();
    let mut buf = String::new();
    let mut tone = SpanTone::Normal;

    let flush = |out: &mut Vec<(String, SpanTone)>, buf: &mut String, tone: SpanTone| {
        if !buf.is_empty() {
            out.push((std::mem::take(buf), tone));
        }
    };

    for ch in raw.chars() {
        match ch {
            '{' if tone == SpanTone::Normal => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Accent;
            }
            '}' if tone == SpanTone::Accent => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Normal;
            }
            '~' if tone == SpanTone::Normal => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Gold;
            }
            '~' if tone == SpanTone::Gold => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Normal;
            }
            '*' if tone == SpanTone::Normal => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Whisper;
            }
            '*' if tone == SpanTone::Whisper => {
                flush(&mut out, &mut buf, tone);
                tone = SpanTone::Normal;
            }
            _ => buf.push(ch),
        }
    }
    flush(&mut out, &mut buf, tone);
    out
}

pub fn visible_char_count(raw: &str) -> usize {
    parse_spans(raw)
        .iter()
        .map(|(text, _)| text.chars().count())
        .sum()
}

/// Wraps styled spans cleanly on Unicode display width while respecting `\n` line breaks
/// and slicing safely by character count (never byte offset) for typewriter reveals.
pub fn wrap_styled(raw: &str, max_width: usize, char_limit: usize) -> Vec<Vec<(char, SpanTone)>> {
    if max_width == 0 {
        return Vec::new();
    }

    // Flatten into visible character stream up to `char_limit`.
    let mut stream = Vec::new();
    let mut remaining = char_limit;
    for (run, tone) in parse_spans(raw) {
        for ch in run.chars() {
            if remaining == 0 {
                break;
            }
            stream.push((ch, tone));
            remaining -= 1;
        }
        if remaining == 0 {
            break;
        }
    }

    let mut lines: Vec<Vec<(char, SpanTone)>> = Vec::new();
    let mut cur: Vec<(char, SpanTone)> = Vec::new();
    let mut cur_w = 0usize;
    let mut i = 0usize;

    while i < stream.len() {
        let (ch, _) = stream[i];
        if ch == '\n' {
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
            i += 1;
            continue;
        }
        if ch == ' ' {
            if !cur.is_empty() && cur_w < max_width {
                cur.push((' ', SpanTone::Normal));
                cur_w += 1;
            }
            i += 1;
            continue;
        }

        // Gather one contiguous non-space word.
        let word_start = i;
        let mut word_w = 0usize;
        while i < stream.len() && stream[i].0 != ' ' && stream[i].0 != '\n' {
            word_w += UnicodeWidthChar::width(stream[i].0).unwrap_or(0);
            i += 1;
        }

        if cur_w > 0 && cur_w + word_w > max_width {
            while cur.last().is_some_and(|(c, _)| *c == ' ') {
                cur.pop();
            }
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
        }

        for &(wc, wt) in &stream[word_start..i] {
            let cw = UnicodeWidthChar::width(wc).unwrap_or(0);
            if cur_w + cw > max_width && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
            cur.push((wc, wt));
            cur_w += cw;
        }
    }

    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
}

pub fn draw_dialogue_box(ui: &mut UiCanvas, spec: &DialogueBoxSpec<'_>) {
    let bg_color = Color::rgb(12, 13, 19);
    let bg = Some(bg_color);
    let panel_h = 11usize;
    let panel_y = ui.rows.saturating_sub(panel_h + 2);
    let panel_w = ui.cols.saturating_sub(8).min(102);
    let panel_x = ui.cols.saturating_sub(panel_w) / 2;

    let panel_rect = Rect::new(panel_x as i32, panel_y as i32, panel_w as i32, panel_h as i32);
    let title = format!(" {} {} ", spec.emblem, spec.speaker);
    ui.draw_panel(
        panel_rect,
        &title,
        PanelStyle {
            border: spec.border,
            border_color: spec.accent,
            title_color: spec.accent,
            bg_color: bg,
        },
    );

    // Subtle gothic corner flourishes on inner left/right margins.
    let top_row = panel_y;
    let bot_row = panel_y + panel_h - 1;
    let left_c = panel_x + 1;
    let right_c = panel_x + panel_w - 2;
    if panel_w > 12 {
        ui.set_cell(left_c as i32, top_row as i32, UiCell::new('◈', spec.accent, bg));
        ui.set_cell(right_c as i32, top_row as i32, UiCell::new('◈', spec.accent, bg));
        ui.set_cell(left_c as i32, bot_row as i32, UiCell::new('◆', spec.accent, bg));
        ui.set_cell(right_c as i32, bot_row as i32, UiCell::new('◆', spec.accent, bg));
    }

    // Speaker epithet header row & faint rule divider.
    let epithet_line = format!("  {}", spec.epithet);
    ui.print_styled(
        (panel_x + 2) as i32,
        (panel_y + 1) as i32,
        &epithet_line,
        Palette::TEXT_MUTED,
        bg,
        false,
        true,
    );

    // Beat pips on the right of the header row.
    if spec.page_count > 1 {
        let mut pips = String::with_capacity(spec.page_count * 2);
        for idx in 0..spec.page_count {
            if idx > 0 {
                pips.push(' ');
            }
            pips.push(if idx == spec.page_index { '◆' } else { '◇' });
        }
        let pips_x = (panel_x + panel_w).saturating_sub(text_width(&pips) + 4);
        ui.print(pips_x, panel_y + 1, &pips, spec.accent, bg);
    }

    let div_len = panel_w.saturating_sub(6);
    if div_len > 0 {
        let div = "─".repeat(div_len);
        ui.print_styled(
            (panel_x + 3) as i32,
            (panel_y + 2) as i32,
            &div,
            Color::rgb(46, 50, 66),
            bg,
            false,
            true,
        );
    }

    // Body text with UTF-8-safe typewriter reveal and inline color tones.
    let text_max_w = panel_w.saturating_sub(8);
    let wrapped = wrap_styled(spec.raw_line, text_max_w, spec.chars_revealed);
    let max_body_rows = panel_h.saturating_sub(6);
    for (row_idx, line) in wrapped.iter().take(max_body_rows).enumerate() {
        let row = (panel_y + 3 + row_idx) as i32;
        for (col, &(ch, tone)) in ((panel_x + 4) as i32..).zip(line.iter()) {
            let (fg, bold, dim) = match tone {
                SpanTone::Normal => (Palette::TEXT_BRIGHT, false, false),
                SpanTone::Accent => (spec.accent, true, false),
                SpanTone::Gold => (Palette::TEXT_GOLD, true, false),
                SpanTone::Whisper => (Color::rgb(148, 156, 178), false, true),
            };
            ui.set_cell(col, row, UiCell::styled(ch, fg, bg, bold, dim));
        }
    }

    // Footer bar: subtle continue arrow on left + action prompts on right.
    let is_complete = spec.chars_revealed >= spec.total_chars;
    let blink_on = (spec.time * 4.0).sin() >= 0.0;
    let indicator = if !is_complete {
        "…"
    } else if blink_on {
        "▼"
    } else {
        "▽"
    };
    ui.print(panel_x + 4, panel_y + panel_h - 2, indicator, spec.accent, bg);

    let prompt_x = (panel_x + panel_w).saturating_sub(text_width(spec.prompt) + 4);
    ui.print(prompt_x, panel_y + panel_h - 2, spec.prompt, Palette::TEXT_GOLD, bg);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styled_dialogue_handles_utf8_markup_safely_at_every_reveal_step() {
        let line = "*She raises the lantern.* “Welcome, ~Ashen One~ — beware the {Dread Keep}…”";
        let total = visible_char_count(line);
        assert!(total > 40);
        for limit in 0..=total {
            let rows = wrap_styled(line, 36, limit);
            assert!(!rows.is_empty());
        }
    }

    #[test]
    fn dialogue_box_renders_at_all_supported_resolutions() {
        for (cols, rows) in [(120, 40), (160, 50), (200, 60)] {
            let mut ui = UiCanvas::new(cols, rows);
            let raw = "“Embers remember.” — ~Rise, wanderer.~";
            draw_dialogue_box(
                &mut ui,
                &DialogueBoxSpec {
                    speaker: "TEST SPEAKER",
                    epithet: "Voice in the Ash",
                    emblem: "◈",
                    accent: Palette::BONFIRE_ORANGE,
                    raw_line: raw,
                    chars_revealed: visible_char_count(raw),
                    total_chars: visible_char_count(raw),
                    page_index: 0,
                    page_count: 3,
                    prompt: "[Space] Continue",
                    time: 0.5,
                    border: BorderKind::Double,
                },
            );
            assert!(ui.get_cell((cols / 2) as i32, (rows - 13) as i32).is_some());
        }
    }
}
