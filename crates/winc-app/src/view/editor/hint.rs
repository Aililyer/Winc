//! 名字旁边的提示气泡：一张小卡片，带一个指向名字的小三角。
//!
//! 气泡在名字所在行的上方，上方放不下时在下方；出现时向名字那一侧滑出并淡入，消失时原地淡出，
//! 与位置浮窗的过渡一致。

use cpui_render::{Font, Stroke};

use super::*;

/// 气泡的高度（逻辑像素）。
const HEIGHT: f32 = 34.0;
/// 文字左右的留白（逻辑像素）。
const PAD: f32 = 14.0;
/// 小三角的高度（逻辑像素），底边宽为它的两倍。
const POINTER: f32 = 6.0;
/// 小三角尖端与名字所在行之间的距离（逻辑像素）。
const GAP: f32 = 2.0;
/// 出现时滑动的距离（逻辑像素）。
const SLIDE: f32 = 3.0;

/// 绘制名字旁的提示气泡；没有气泡、它挂的文档不是当前文档，或名字不在屏幕上（包括编辑区被
/// 铺满的终端面板遮住）时不绘制。
pub(in crate::view) fn draw_name_hint(app: &App, frame: &mut Frame<'_>) {
    let Some(hint) = &app.jumps.name_hint else {
        return;
    };
    if app.overlay_area() != app.layout.editor {
        return;
    }
    if app.editor.active().map(|d| d.id) != Some(hint.doc) {
        return;
    }
    let editor = app.layout.editor;
    let line_h = app.fonts.line_height;
    let Some((name_x, top)) = app
        .anchor_point(hint.anchor)
        .filter(|&(_, y)| y >= editor.y && y + line_h <= editor.bottom())
    else {
        return;
    };

    let p = &*app.palette;
    let w = frame.measure(Font::ui(app.fonts.ui), &hint.text) + 2.0 * PAD;
    let right = editor.right() - SCROLLBAR_HIT - 8.0;
    let x = (name_x - 20.0).min(right - w).max(editor.x + 8.0).round();
    let above = top - GAP - POINTER - HEIGHT >= editor.y + 4.0;
    let y = if above {
        top - GAP - POINTER - HEIGHT
    } else {
        top + line_h + GAP + POINTER
    };

    // 出现：不透明度二次缓出，位置三次缓出；消失：原地淡出，二次缓入。
    let (opacity, away) = match (hint.fade_in, hint.fade_out) {
        (_, Some(out)) => {
            let t = out.linear();
            (1.0 - t * t, 0.0)
        }
        (Some(fade_in), None) => {
            let t = fade_in.linear();
            (1.0 - (1.0 - t).powi(2), (1.0 - t).powi(3))
        }
        (None, None) => (1.0, 0.0),
    };
    let toward_name = if above { 1.0 } else { -1.0 };
    let card = Rect::new(x, (y + toward_name * SLIDE * away).round(), w, HEIGHT);
    let tip_x = (name_x + 6.0)
        .clamp(card.x + 16.0, (card.right() - 16.0).max(card.x + 16.0))
        .round();

    frame.with_opacity(opacity, |frame| {
        draw_card(frame, p, card, RADIUS_POPUP, p.popup_bg);
        draw_pointer(frame, p, card, tip_x, above);
        ui_text(frame, app, card.x + PAD, card, &hint.text, p.text, card);
    });
}

/// 在卡片 `card` 的下边（`down` 为真）或上边绘制一个尖端横坐标为 `tip_x` 的小三角，填充与
/// 卡片相同，两条斜边描上卡片的边框色；三角的底边遮住卡片在那一段的边框，与卡片连成一体。
fn draw_pointer(frame: &mut Frame<'_>, p: &Palette, card: Rect, tip_x: f32, down: bool) {
    let edge = if down { card.bottom() } else { card.y };
    let dir = if down { 1.0 } else { -1.0 };
    // 每半个逻辑像素一条，自底边向尖端逐条收窄；第一条压住卡片的边框。
    let steps = (POINTER * 2.0) as usize;
    for i in 0..=steps {
        let d = i as f32 * 0.5;
        let half = POINTER - d;
        let y = if down { edge + d - 1.0 } else { edge - d + 0.5 };
        let strip = Rect::new(tip_x - half, y, 2.0 * half, 0.5);
        frame.rect(strip, p.popup_bg);
    }
    let tip = (tip_x, edge + dir * POINTER);
    let lines = [
        Stroke::Line(tip_x - POINTER, edge, tip.0, tip.1),
        Stroke::Line(tip.0, tip.1, tip_x + POINTER, edge),
    ];
    frame.stroke(&lines, 1.0, p.popup_border, frame.bounds());
}

/// 鼠标悬停在多语言视觉替换译文或缺失 key 上时，展示原始 key 及全部已加载语言的译文卡片。
pub(in crate::view) fn draw_l10n_hover(app: &App, frame: &mut Frame<'_>) {
    let Some(index) = app.l10n.hovered else {
        return;
    };
    if !app.l10n_enabled()
        || app.l10n.store.is_empty()
        || app.overlays.context_menu.is_some()
        || app.settings.open
        || app.overlay_area() != app.layout.editor
    {
        return;
    }
    let Some((anchor, key, missing)) = app.hits.l10n_hints.get(index) else {
        return;
    };
    let p = &*app.palette;
    let editor = app.layout.editor;
    let key_font = Font::mono(app.fonts.ui_small);
    let label_font = Font::ui(app.fonts.ui_small);
    let max_w = (editor.w - 32.0).clamp(180.0, 460.0);
    let pad_x = 12.0;
    let pad_y = 8.0;
    let row_h = (app.fonts.ui_small * 1.65).round().max(18.0);

    let translations = app.l10n.store.all_translations(key);
    let shown: Vec<(&str, String)> = translations
        .into_iter()
        .take(8)
        .map(|(loc, val)| (loc, winc_l10n::format_inline_text(val, 64)))
        .collect();

    let mut lang_col_w = 0.0f32;
    for (loc, _) in &shown {
        lang_col_w = lang_col_w.max(frame.measure(label_font, loc));
    }
    let col_gap = if shown.is_empty() { 0.0 } else { 10.0 };

    let mut content_w = frame.measure(key_font, key);
    if *missing {
        content_w =
            content_w.max(frame.measure(label_font, winc_i18n::t!("settings-i18n-hover-missing")));
    }
    for (_, val) in &shown {
        content_w = content_w.max(lang_col_w + col_gap + frame.measure(label_font, val));
    }
    let card_w = (content_w + 2.0 * pad_x).min(max_w);
    let extra_rows = usize::from(*missing) + shown.len();
    let sep_gap = if extra_rows > 0 { 8.0 } else { 0.0 };
    let card_h = 2.0 * pad_y + row_h + sep_gap + extra_rows as f32 * row_h;

    let x = anchor
        .x
        .min(editor.right() - SCROLLBAR_HIT - 8.0 - card_w)
        .max(editor.x + 8.0)
        .round();
    let above = anchor.y - 6.0 - card_h >= editor.y + 4.0;
    let y = if above {
        (anchor.y - 6.0 - card_h).round()
    } else {
        (anchor.bottom() + 6.0)
            .min(editor.bottom() - card_h - 4.0)
            .max(editor.y + 4.0)
            .round()
    };

    let card = Rect::new(x, y, card_w, card_h);
    draw_card(frame, p, card, RADIUS_POPUP, p.popup_bg);

    let clip = card.inset(pad_x, 0.0);
    let mut top = card.y + pad_y;
    let key_row = Rect::new(card.x + pad_x, top, card.w - 2.0 * pad_x, row_h);
    let key_base = baseline_in(key_row, app.metrics.mono.ascent, app.metrics.mono.descent);
    frame.text(key_font, (key_row.x, key_base), key, p.accent, clip);
    top += row_h;

    if extra_rows > 0 {
        let sep = Rect::new(
            card.x + pad_x,
            (top + 3.0).round(),
            card.w - 2.0 * pad_x,
            1.0,
        );
        frame.rect_clipped(sep, 0.0, p.separator, card);
        top += sep_gap;
    }

    if *missing {
        let row = Rect::new(card.x + pad_x, top, card.w - 2.0 * pad_x, row_h);
        ui_text_small(
            frame,
            app,
            row.x,
            row,
            winc_i18n::t!("settings-i18n-hover-missing"),
            p.warning,
            clip,
        );
        top += row_h;
    }

    for (loc, val) in &shown {
        let row = Rect::new(card.x + pad_x, top, card.w - 2.0 * pad_x, row_h);
        ui_text_small(frame, app, row.x, row, loc, p.text_muted, clip);
        let val_x = row.x + lang_col_w + col_gap;
        let val_w = (row.right() - val_x).max(0.0);
        let text = ellipsize(frame, val, app.fonts.ui_small, val_w);
        ui_text_small(frame, app, val_x, row, &text, p.text, clip);
        top += row_h;
    }
}
