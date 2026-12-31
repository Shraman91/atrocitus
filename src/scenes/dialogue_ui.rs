use crate::assets::palette::Palette;
use crate::engine::color::Color;
use crate::ui::UiCanvas;
use crate::ui::canvas::{BorderKind, PanelStyle};
use crate::ui::layout::{Rect, text_width};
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
    pub portrait: bool,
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

    // Lay out the complete line first so a partially revealed word never jumps rows.
    let mut stream = Vec::new();
    for (run, tone) in parse_spans(raw) {
        stream.extend(run.chars().map(|ch| (ch, tone)));
    }

    let mut lines = Vec::new();
    let mut cur: Vec<(usize, char, SpanTone)> = Vec::new();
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
                cur.push((i, ' ', SpanTone::Normal));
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
            while cur.last().is_some_and(|(_, c, _)| *c == ' ') {
                cur.pop();
            }
            lines.push(std::mem::take(&mut cur));
            cur_w = 0;
        }

        for (offset, &(wc, wt)) in stream[word_start..i].iter().enumerate() {
            let cw = UnicodeWidthChar::width(wc).unwrap_or(0);
            if cur_w + cw > max_width && !cur.is_empty() {
                lines.push(std::mem::take(&mut cur));
                cur_w = 0;
            }
            cur.push((word_start + offset, wc, wt));
            cur_w += cw;
        }
    }

    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    lines
        .into_iter()
        .map(|line| {
            line.into_iter()
                .take_while(|(index, _, _)| *index < char_limit)
                .map(|(_, ch, tone)| (ch, tone))
                .collect()
        })
        .collect()
}

pub fn draw_dialogue_box(ui: &mut UiCanvas, spec: &DialogueBoxSpec<'_>) -> Option<Rect> {
    let bg = Some(Color::rgb(18, 16, 19));
    let footer = Color::rgb(27, 23, 25);
    let brass = Color::rgb(113, 92, 69);
    let panel_h = if spec.portrait { 13usize } else { 11 };
    let panel_y = ui.rows.saturating_sub(panel_h + 2);
    let panel_w = ui
        .cols
        .saturating_sub(8)
        .min(if spec.portrait { 96 } else { 86 });
    if panel_w < 40 || ui.rows < panel_h {
        return None;
    }
    let panel_x = ui.cols.saturating_sub(panel_w) / 2;

    let panel_rect = Rect::new(
        panel_x as i32,
        panel_y as i32,
        panel_w as i32,
        panel_h as i32,
    );
    let title = format!(" {} {} ", spec.emblem, spec.speaker);
    ui.draw_panel(
        panel_rect,
        &title,
        PanelStyle {
            border: spec.border,
            border_color: brass,
            title_color: Palette::TEXT_BRIGHT,
            bg_color: bg,
        },
    );

    ui.print_styled(
        (panel_x + 4) as i32,
        (panel_y + 1) as i32,
        spec.epithet,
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
            brass,
            bg,
            false,
            true,
        );
    }

    // Body text with UTF-8-safe typewriter reveal and inline color tones.
    let text_inset = if spec.portrait { 22 } else { 4 };
    let text_max_w = panel_w.saturating_sub(text_inset + 4);
    let wrapped = wrap_styled(spec.raw_line, text_max_w, spec.chars_revealed);
    let max_body_rows = panel_h.saturating_sub(6);
    for (row_idx, line) in wrapped.iter().take(max_body_rows).enumerate() {
        let row = (panel_y + 3 + row_idx) as i32;
        let mut col = (panel_x + text_inset) as i32;
        for &(ch, tone) in line {
            let (fg, bold, dim) = match tone {
                SpanTone::Normal => (Palette::TEXT_BRIGHT, false, false),
                SpanTone::Accent => (spec.accent, true, false),
                SpanTone::Gold => (Palette::TEXT_GOLD, true, false),
                SpanTone::Whisper => (Color::rgb(180, 163, 150), false, false),
            };
            let width = UnicodeWidthChar::width(ch).unwrap_or(0) as i32;
            if width > 0 {
                ui.print_styled(col, row, ch.encode_utf8(&mut [0; 4]), fg, bg, bold, dim);
                col += width;
            }
        }
    }

    let footer_row = panel_y + panel_h - 2;
    ui.fill_rect(
        &Rect::from_dims((panel_x + 1) as i32, footer_row as i32, panel_w - 2, 1),
        footer,
    );
    let is_complete = spec.chars_revealed >= spec.total_chars;
    let glow = 0.65 + 0.35 * (spec.time * 2.5).cos();
    let indicator = if is_complete { "▾" } else { "…" };
    let ink = brass.lerp(spec.accent, if is_complete { glow } else { 0.35 });
    ui.print(panel_x + 4, footer_row, indicator, ink, Some(footer));

    let prompt_x = (panel_x + panel_w).saturating_sub(text_width(spec.prompt) + 4);
    ui.print(
        prompt_x,
        footer_row,
        spec.prompt,
        Palette::TEXT_GOLD,
        Some(footer),
    );
    spec.portrait
        .then(|| Rect::from_dims((panel_x + 4) as i32, (panel_y + 3) as i32, 15, 8))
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
    fn revealing_a_word_keeps_its_final_line_position() {
        let line = "Ash {remembers}";
        let partial = wrap_styled(line, 10, 6);
        assert_eq!(
            partial[0].iter().map(|&(ch, _)| ch).collect::<String>(),
            "Ash"
        );
        assert_eq!(
            partial[1],
            vec![('r', SpanTone::Accent), ('e', SpanTone::Accent)]
        );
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
                    portrait: false,
                },
            );
            assert!(ui.get_cell((cols / 2) as i32, (rows - 13) as i32).is_some());
        }
    }
}
