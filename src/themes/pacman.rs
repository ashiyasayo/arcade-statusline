use crate::helpers::*;
use crate::models::{Input, RawState};
use crate::settings::read_effort_level;
use crate::themes::Theme;

const MIN_TOTAL_W: usize = 30;
const PAD: usize = 1;
const BORDER: usize = 2; // left + right border chars

const ANIM_PATH: &str = "/tmp/.claude-pacman-chomp";

// Colours
const BLUE: &str = "\x1b[38;5;27m";
const RED: &str = "\x1b[1;31m";
const PURPLE: &str = "\x1b[1;35m";
const YELLOW: &str = "\x1b[1;33m";
const WHITE: &str = "\x1b[0;37m";

/// Toggle chomp state, return (pac_char, g1_char, g2_char)
fn animation() -> (&'static str, &'static str, &'static str) {
    let current = std::fs::read_to_string(ANIM_PATH)
        .unwrap_or_default()
        .trim()
        .to_string();
    if current == "1" {
        let _ = std::fs::write(ANIM_PATH, "0");
        // mouth closed, ghost legs swap
        ("●", "ᗩ", "ᗣ")
    } else {
        let _ = std::fs::write(ANIM_PATH, "1");
        // mouth open, ghost legs: ᗣ / ᗩ
        ("ᗧ", "ᗣ", "ᗩ")
    }
}

/// Repeat horizontal line character
fn rep_hline(n: usize) -> String {
    (0..n).map(|_| format!("{BLUE}═{NC}")).collect()
}

/// Minimum spacing between the left and right blocks of a status line.
const STATUS_MIN_GAP: usize = 2;

/// 將狀態列左右區塊對齊到 `width`；保留最少間距仍放不下時回傳 None，交由呼叫端改用精簡版本。
fn align_status_line(left: &str, right: &str, width: usize) -> Option<String> {
    let content_width = visible_width(left) + visible_width(right);
    if content_width + STATUS_MIN_GAP > width {
        return None;
    }
    Some(format!("{left}{}{right}", " ".repeat(width - content_width)))
}

pub struct Pacman;

impl Theme for Pacman {
    fn render(&self, input: &Input, _state: &RawState, max_width: usize) -> String {
        let total_w = max_width.max(MIN_TOTAL_W);
        let map_w = total_w - BORDER - PAD * 2;
        let pac_min = map_w.min(12);

        let ctx_int = input.context_window.used_int() as usize;
        let ctx_remain = input.context_window.remain();
        let five = &input.rate_limits.five_hour;
        let week = &input.rate_limits.seven_day;

        let five_int = five.as_ref().map(|r| r.used_int() as usize).unwrap_or(0);
        let week_int = week.as_ref().map(|r| r.used_int() as usize).unwrap_or(0);
        let five_remain = five.as_ref().map(|r| r.remain()).unwrap_or(100);
        let week_remain = week.as_ref().map(|r| r.remain()).unwrap_or(100);

        let (pac_char, g1_char, g2_char) = animation();

        // ── Positions ───────────────────────────────────────────────
        let mut pac_pos = pac_min + ctx_int * (map_w - 1 - pac_min) / 100;
        if pac_pos < pac_min { pac_pos = pac_min; }
        if pac_pos >= map_w { pac_pos = map_w - 1; }

        let mut g1: i32 = -1;
        let mut g2: i32 = -1;
        let mut game_over = false;
        let mut g2_caged = false;

        // 5h ghost (red, g1)
        if five.is_some() {
            if five_int >= 100 {
                g1 = pac_pos as i32;
                game_over = true;
            }
            // g1_pending handled below after ROOM_W
        }

        // 7d ghost (purple, g2) — caged when remaining > 50%
        if week.is_some() {
            if week_remain > 50 {
                g2_caged = true;
            }
            if !g2_caged && week_int >= 100 {
                g2 = pac_pos as i32;
                game_over = true;
            }
        }

        // Room offset
        let room_w: usize = if g2_caged { 5 } else { 0 }; // 3 interior + 1 wall + 1 gap
        if g2_caged && pac_pos < room_w {
            pac_pos = room_w;
        }

        // Resolve pending ghost positions
        if five.is_some() && five_int < 100 {
            let g1_start = room_w;
            g1 = (g1_start + five_int * pac_pos.saturating_sub(g1_start) / 100) as i32;
        }
        if week.is_some() && !g2_caged && week_int < 100 {
            g2 = (week_int * pac_pos / 100) as i32;
        }

        // Resolve overlaps
        if !game_over {
            if g1 >= 0 && g1 as usize >= pac_pos && pac_pos > 0 { g1 = pac_pos as i32 - 1; }
            if g2 >= 0 && g2 as usize >= pac_pos && pac_pos > 0 { g2 = pac_pos as i32 - 1; }
        }
        if g1 >= 0 && g2 >= 0 && g1 == g2 {
            if five_int <= week_int { if g1 > 0 { g1 -= 1; } }
            else if g2 > 0 { g2 -= 1; }
        }
        if !game_over {
            if g1 >= 0 && g1 as usize == pac_pos && pac_pos > 0 { g1 = pac_pos as i32 - 1; }
            if g2 >= 0 && g2 as usize == pac_pos && pac_pos > 0 { g2 = pac_pos as i32 - 1; }
        }

        // GAME OVER removed from game line — shown in footer instead

        // Cherry at 95% context
        let cherry_pos = pac_min + 95 * (map_w - 1 - pac_min) / 100;

        // ── Build game line ─────────────────────────────────────────
        let mut game = String::new();

        // Caged ghost room (3 interior + wall + gap)
        if g2_caged {
            if pac_char == "ᗧ" {
                // Ghost on left side of room
                game += &format!("{PURPLE}{g2_char}{NC}  {BLUE}▌{NC} ");
            } else {
                // Ghost on right side of room
                game += &format!("  {PURPLE}{g2_char}{NC}{BLUE}▌{NC} ");
            }
        }

        for i in room_w..map_w {
            if game_over && i == pac_pos {
                // Ghost caught pac-man
                if g1 >= 0 && g1 as usize == pac_pos {
                    game += &format!("{RED}{g1_char}{NC}");
                } else {
                    game += &format!("{PURPLE}{g2_char}{NC}");
                }
            } else if !game_over && i == pac_pos {
                game += &format!("{YELLOW}{pac_char}{NC}");
            } else if g1 >= 0 && i == g1 as usize && !(game_over && g1 as usize == pac_pos) {
                game += &format!("{RED}{g1_char}{NC}");
            } else if g2 >= 0 && i == g2 as usize && !(game_over && g2 as usize == pac_pos) {
                game += &format!("{PURPLE}{g2_char}{NC}");
            } else if i > pac_pos && i == cherry_pos {
                game += &format!("{RED}ᐝ{NC}");
            } else if i > pac_pos {
                game += &format!("{WHITE}·{NC}");
            } else {
                game.push(' ');
            }
        }

        // ── Border ──────────────────────────────────────────────────
        let hline_w = map_w + PAD * 2;
        let top_border = format!("{BLUE}╭{NC}{}{BLUE}╮{NC}", rep_hline(hline_w));
        let bot_border = format!("{BLUE}╰{NC}{}{BLUE}╯{NC}", rep_hline(hline_w));
        let game_line = format!("{BLUE}║{NC} {game} {BLUE}║{NC}");

        // ── Header ──────────────────────────────────────────────────
        let ctx_size = input.context_window.size().map(fmt_tokens).unwrap_or_default();
        let model_str = input.model.display().unwrap_or_default();

        let left_base = format!("{ORANGE}CLAUDE{NC}");
        let mut left_full = left_base.clone();
        if let Some(v) = &input.version {
            left_full += &format!(" {DIM}v{v}{NC}");
        }

        let ctx_c = colour_remain(ctx_remain);
        let right_context = format!("{YELLOW}ᗧ{NC}{DIM}ontext{NC} {ctx_c} {DIM}left{NC}");
        let mut right_full = String::new();
        if !model_str.is_empty() { right_full += &format!("{WHITE}{model_str}{NC} "); }
        if !ctx_size.is_empty() { right_full += &format!("{DIM}{ctx_size}{NC} "); }
        right_full += &right_context;

        // 寬度不足時依序精簡：先拿掉版本號，再拿掉模型名稱與 context 大小；
        // 最精簡版本最多 6 + 2 + 17 = 25 欄，在 MIN_TOTAL_W 下必定放得下。
        let candidates = [
            (&left_full, &right_full),
            (&left_base, &right_full),
            (&left_base, &right_context),
        ];
        let header = candidates
            .into_iter()
            .find_map(|(left, right)| align_status_line(left, right, total_w))
            .unwrap_or_else(|| format!("{left_base}{}{right_context}", " ".repeat(STATUS_MIN_GAP)));

        // ── Footer ──────────────────────────────────────────────────
        let mut footer = String::new();

        if week.is_some() || five.is_some() {
            // 額度區塊：完整版含重置倒數，精簡版只保留剩餘百分比
            let limit_block = |with_reset: bool| -> String {
                let mut block = String::new();
                if let Some(w) = week {
                    block += &format!("{PURPLE}ᗩ{NC} {DIM}7d{NC} {}", colour_remain(week_remain));
                    if let Some(reset) = w.resets_at.filter(|_| with_reset) {
                        block += &format!(" {DIM}↓{}{NC}", fmt_reset(reset));
                    }
                }
                if let Some(f) = five {
                    if !block.is_empty() { block += "  "; }
                    block += &format!("{RED}ᗩ{NC} {DIM}5h{NC} {}", colour_remain(five_remain));
                    if let Some(reset) = f.resets_at.filter(|_| with_reset) {
                        block += &format!(" {DIM}↓{}{NC}", fmt_reset(reset));
                    }
                }
                block
            };
            let limits_full = limit_block(true);
            let limits_compact = limit_block(false);

            let limit_line = if game_over {
                // GAME OVER 靠右且一定保留；放不下時先拿掉重置時間。
                // 最精簡版本最多 18 + 2 + 9 = 29 欄，在 MIN_TOTAL_W 下必定放得下。
                let game_over_label = format!("{RED}GAME OVER{NC}");
                [&limits_full, &limits_compact]
                    .into_iter()
                    .find_map(|limits| align_status_line(limits, &game_over_label, total_w))
                    .unwrap_or_else(|| {
                        format!("{limits_compact}{}{game_over_label}", " ".repeat(STATUS_MIN_GAP))
                    })
            } else {
                // effort 緊接在額度後方；放不下時先拿掉重置時間，再拿掉 effort。
                let effort = read_effort_level()
                    .filter(|s| !s.is_empty())
                    .map(|e| format!("  {DIM}{e}{NC}"))
                    .unwrap_or_default();
                [
                    format!("{limits_full}{effort}"),
                    format!("{limits_compact}{effort}"),
                    limits_compact.clone(),
                ]
                .into_iter()
                .find(|line| visible_width(line) <= total_w)
                .unwrap_or(limits_compact)
            };

            footer = format!("\n{limit_line}");
        }

        // ── Combine: pad all lines to uniform visible width ─────────
        let footer_trimmed = footer.trim_start_matches('\n').to_string();
        let mut widths = vec![
            visible_width(&header),
            visible_width(&top_border),
            visible_width(&game_line),
            visible_width(&bot_border),
        ];
        if !footer_trimmed.is_empty() {
            widths.push(visible_width(&footer_trimmed));
        }
        let max_vis = widths.into_iter().max().unwrap_or(total_w);
        let target = max_vis.max(total_w);
        let mut result = format!(
            "{}\n{}\n{}\n{}",
            pad_to_width(&header, target),
            pad_to_width(&top_border, target),
            pad_to_width(&game_line, target),
            pad_to_width(&bot_border, target),
        );
        if !footer_trimmed.is_empty() {
            result += &format!("\n{}", pad_to_width(&footer_trimmed, target));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ContextWindow, ModelField, RateLimit, RateLimits};

    // 輸出行序：0 header、1 上框、2 遊戲列、3 下框、4 footer
    const BOARD_LINES: std::ops::RangeInclusive<usize> = 1..=3;

    fn render_lines(input: &Input, width: usize) -> Vec<String> {
        Pacman
            .render(input, &RawState::default(), width)
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn full_status_input() -> Input {
        Input {
            model: ModelField::Obj {
                display_name: Some("Opus".to_string()),
                id: None,
            },
            version: Some("2.1.0".to_string()),
            context_window: ContextWindow {
                used_percentage: 50.0,
                context_window_size: Some(1_000_000),
                total_tokens: None,
            },
            rate_limits: RateLimits {
                // resets_at 設為 None，避免倒數字串長度隨執行時間變動
                five_hour: Some(RateLimit {
                    used_percentage: 50.0,
                    resets_at: None,
                }),
                seven_day: Some(RateLimit {
                    used_percentage: 50.0,
                    resets_at: None,
                }),
            },
        }
    }

    #[test]
    fn test_board_lines_match_requested_width() {
        let input = Input::default();
        for width in [40, 80, 120] {
            let lines = render_lines(&input, width);
            for index in BOARD_LINES {
                assert_eq!(
                    visible_width(&lines[index]),
                    width,
                    "board line {index} at width {width}: {:?}",
                    lines[index],
                );
            }
        }
    }

    #[test]
    fn test_wider_width_extends_map() {
        // context 0% 時 Pac-Man 固定在起點，其右側皆為豆子，豆子數量反映地圖長度
        let input = Input::default();
        let count_dots = |width: usize| render_lines(&input, width)[2].matches('·').count();

        let narrow_dots = count_dots(40);
        let wide_dots = count_dots(100);

        assert!(narrow_dots > 0);
        assert_eq!(wide_dots - narrow_dots, 60);
    }

    #[test]
    fn test_width_below_minimum_is_clamped() {
        let input = Input::default();
        for width in [0, 10, MIN_TOTAL_W - 1] {
            let lines = render_lines(&input, width);
            for index in BOARD_LINES {
                assert_eq!(visible_width(&lines[index]), MIN_TOTAL_W);
            }
        }
    }

    #[test]
    fn test_all_lines_fit_width_with_full_status_content() {
        let width = 60;
        let lines = render_lines(&full_status_input(), width);

        assert_eq!(lines.len(), 5, "expected header, board and footer");
        assert!(lines[0].contains("50%"));
        assert!(lines[4].contains("5h"));
        for line in &lines {
            assert_eq!(
                visible_width(line),
                width,
                "line width {} != {width}: {line:?}",
                visible_width(line),
            );
        }
    }

    #[test]
    fn test_header_fits_narrow_width_with_full_status_content() {
        // 完整 header 需 39 欄；更窄時必須精簡內容而不是超出寬度
        for width in [30, 35, 38] {
            let lines = render_lines(&full_status_input(), width);
            assert_eq!(
                visible_width(&lines[0]),
                width,
                "header at width {width}: {:?}",
                lines[0],
            );
            assert!(lines[0].contains("50%"), "header lost context remaining: {:?}", lines[0]);
        }
    }

    #[test]
    fn test_header_drops_version_before_model_details() {
        // 寬度 35：放不下版本號，但仍放得下模型名稱與 context 大小（6 + 2 + 24 = 32）
        let header = &render_lines(&full_status_input(), 35)[0];

        assert!(!header.contains("v2.1.0"), "{header:?}");
        assert!(header.contains("Opus"), "{header:?}");
        assert!(header.contains("1M"), "{header:?}");
    }

    #[test]
    fn test_header_keeps_full_details_when_width_allows() {
        // 寬度 39：剛好容納完整 header（13 + 2 + 24）
        let header = &render_lines(&full_status_input(), 39)[0];

        assert!(header.contains("v2.1.0"), "{header:?}");
        assert!(header.contains("Opus"), "{header:?}");
        assert!(header.contains("1M"), "{header:?}");
        assert_eq!(visible_width(header), 39);
    }

    /// 帶重置時間的狀態：7d 顯示 `↓6d23h`、5h 顯示 `↓4h59m`（各留緩衝避免執行期間跨分鐘）
    fn status_with_reset_times(five_hour_used: f64) -> Input {
        let now = crate::state::now_epoch();
        let mut input = full_status_input();
        input.rate_limits.seven_day = Some(RateLimit {
            used_percentage: 50.0,
            resets_at: Some(now + 6 * 86_400 + 23 * 3_600 + 1_800),
        });
        input.rate_limits.five_hour = Some(RateLimit {
            used_percentage: five_hour_used,
            resets_at: Some(now + 4 * 3_600 + 59 * 60 + 30),
        });
        input
    }

    #[test]
    fn test_footer_fits_narrow_width_with_reset_times() {
        // 兩組重置時間需 32 欄，窄於此時必須精簡內容而不是超出寬度
        for width in [30, 31] {
            let lines = render_lines(&status_with_reset_times(50.0), width);
            assert_eq!(
                visible_width(&lines[4]),
                width,
                "footer at width {width}: {:?}",
                lines[4],
            );
            assert!(lines[4].contains("7d"), "{:?}", lines[4]);
            assert!(lines[4].contains("5h"), "{:?}", lines[4]);
        }
    }

    #[test]
    fn test_footer_drops_reset_times_when_too_narrow() {
        let footer = &render_lines(&status_with_reset_times(50.0), 30)[4];

        assert!(!footer.contains('↓'), "{footer:?}");
        assert!(footer.contains("50%"), "{footer:?}");
    }

    #[test]
    fn test_footer_keeps_reset_times_when_width_allows() {
        let footer = &render_lines(&status_with_reset_times(50.0), 80)[4];

        assert!(footer.contains("6d23h"), "{footer:?}");
        assert!(footer.contains("4h59m"), "{footer:?}");
    }

    #[test]
    fn test_game_over_footer_fits_narrow_width_with_reset_times() {
        // 完整 GAME OVER footer 需 42 欄；窄寬度下仍必須保留 GAME OVER
        let lines = render_lines(&status_with_reset_times(100.0), 30);

        assert_eq!(visible_width(&lines[4]), 30, "{:?}", lines[4]);
        assert!(lines[4].contains("GAME OVER"), "{:?}", lines[4]);
    }

    #[test]
    fn test_game_over_footer_fits_width() {
        let mut input = full_status_input();
        input.rate_limits.five_hour = Some(RateLimit {
            used_percentage: 100.0,
            resets_at: None,
        });
        let width = 60;
        let lines = render_lines(&input, width);

        assert!(lines[4].contains("GAME OVER"));
        for line in &lines {
            assert_eq!(visible_width(line), width, "{line:?}");
        }
    }
}
