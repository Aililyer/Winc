//! 多语言行内视觉替换（Replace）、缺失下划线、多语言悬停卡片与状态栏切换的集成测试。

use std::fs;
use std::sync::Arc;

use super::*;
use crate::app::StatusItem;
use crate::layout::Setting;

#[test]
fn inline_l10n_replaces_non_cursor_lines_underlines_missing_and_hovers() {
    let dir = std::env::temp_dir().join(format!("winc-app-l10n-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src/locales")).unwrap();
    fs::write(
        dir.join("src/locales/zh-CN.json"),
        r#"{"home": {"title": "首页标题"}}"#,
    )
    .unwrap();
    fs::write(
        dir.join("src/locales/en.json"),
        r#"{"home": {"title": "Home Title"}}"#,
    )
    .unwrap();
    let code = dir.join("src/App.ts");
    fs::write(
        &code,
        "const a = t('home.title');\nconst b = t('home.title');\nconst c = t('missing.key');\n",
    )
    .unwrap();

    let mut app = app_with(&dir, false);
    app.l10n.store = Arc::new(winc_l10n::LocaleStore::load(&dir, None));
    app.open_path(&code);
    // 光标在第 0 行：第 0 行应保持展开，第 1 行视觉替换，第 2 行缺失下划线。
    paint(&mut app);

    assert_eq!(app.l10n.store.active_locale(), Some("zh-CN"));
    assert_eq!(app.hits.l10n_hints.len(), 2);
    assert_eq!(app.hits.l10n_hints[0].1, "home.title");
    assert!(!app.hits.l10n_hints[0].2);
    assert_eq!(app.hits.l10n_hints[1].1, "missing.key");
    assert!(app.hits.l10n_hints[1].2);

    // 悬停到第一个替换译文上：记录悬停并正常绘制多语言卡片。
    let (rect, _, _) = app.hits.l10n_hints[0];
    app.update_l10n_hover(rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
    assert_eq!(app.l10n.hovered, Some(0));
    paint(&mut app);

    // 光标移到第 1 行后，第 1 行展开，第 0 行转为视觉替换。
    let line1 = app.editor.active().unwrap().text().line_start(1);
    app.select(line1, line1);
    paint(&mut app);
    assert_eq!(app.hits.l10n_hints.len(), 2);
    assert_eq!(app.hits.l10n_hints[0].1, "home.title");

    // 状态栏出现可点击的 i18n 项，且可切换显示语言与关闭行内提示。
    assert!(
        app.hits
            .status
            .iter()
            .any(|(_, item)| *item == StatusItem::I18n)
    );
    app.set_l10n_locale("en");
    assert_eq!(app.l10n.store.active_locale(), Some("en"));

    app.settings_toggle(Setting::I18nInlineHints);
    assert!(!app.l10n_enabled());
    paint(&mut app);
    assert!(app.hits.l10n_hints.is_empty());

    let _ = fs::remove_dir_all(&dir);
}
