use std::fs;
use std::path::PathBuf;

use super::*;

fn temp_workspace(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("winc-l10n-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn parses_nested_json_with_comments_and_trailing_commas() {
    let text = r#"{
        // 首页文案
        "home": {
            "title": "首页",
            "welcome": "欢迎使用\nWinc",
        },
        "flat.key": "直接键",
    }"#;
    let map = parse_js_or_json(text);
    assert_eq!(map.get("home.title").map(String::as_str), Some("首页"));
    assert_eq!(
        map.get("home.welcome").map(String::as_str),
        Some("欢迎使用\nWinc")
    );
    assert_eq!(map.get("flat.key").map(String::as_str), Some("直接键"));
}

#[test]
fn parses_js_and_ts_exports() {
    let ts = r#"
        // TypeScript 导出
        export default {
            nav: {
                home: '主页',
                settings: "设置",
                about: `关于`,
            },
            'dotted.key': '点号键',
        } as const;
    "#;
    let map = parse_js_export(ts);
    assert_eq!(map.get("nav.home").map(String::as_str), Some("主页"));
    assert_eq!(map.get("nav.settings").map(String::as_str), Some("设置"));
    assert_eq!(map.get("nav.about").map(String::as_str), Some("关于"));
    assert_eq!(map.get("dotted.key").map(String::as_str), Some("点号键"));

    let cjs = r#"module.exports = { auth: { login: '登录' } };"#;
    let map2 = parse_js_export(cjs);
    assert_eq!(map2.get("auth.login").map(String::as_str), Some("登录"));
}

#[test]
fn parses_nested_yaml() {
    let yaml = r#"
# 注释
home:
  title: 首页
  subtitle: "快速编辑"
  note: 'Don''t stop'
  multi: |
    第一行
    第二行
"#;
    let map = parse_yaml(yaml);
    assert_eq!(map.get("home.title").map(String::as_str), Some("首页"));
    assert_eq!(
        map.get("home.subtitle").map(String::as_str),
        Some("快速编辑")
    );
    assert_eq!(map.get("home.note").map(String::as_str), Some("Don't stop"));
    assert_eq!(
        map.get("home.multi").map(String::as_str),
        Some("第一行\n第二行")
    );
}

#[test]
fn scans_i18n_calls_and_skips_dynamic_or_declarations() {
    let fns: Vec<String> = DEFAULT_FUNCTION_NAMES
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
    let mut hits = Vec::new();

    let line = r#"const a = t('home.title') + this.$t("nav.save", { count }) + i18n.t(`ok`);"#;
    scan_line(line, &fns, &mut hits);
    assert_eq!(hits.len(), 3);
    assert_eq!(hits[0].key, "home.title");
    assert_eq!(&line[hits[0].byte_range.clone()], "'home.title'");
    assert_eq!(hits[1].key, "nav.save");
    assert_eq!(&line[hits[1].byte_range.clone()], "\"nav.save\"");
    assert_eq!(hits[2].key, "ok");

    // 动态插值、拼接与函数定义不应命中。
    scan_line(
        "function t('x') {} t(`a.${b}`) t('a' + b) foo('bar')",
        &fns,
        &mut hits,
    );
    assert!(hits.is_empty());
}

#[test]
fn discovers_locales_and_reads_vscode_i18n_mage_config() {
    let root = temp_workspace("discover");
    fs::create_dir_all(root.join(".vscode")).unwrap();
    fs::create_dir_all(root.join("custom/lang/zh-CN")).unwrap();
    fs::create_dir_all(root.join("custom/lang/en")).unwrap();
    fs::write(
        root.join(".vscode/settings.json"),
        r#"{
            "i18n-mage.workspace.langPath": "custom/lang",
            "i18n-mage.general.displayLanguage": "zh-CN",
            "i18n-mage.writeRules.maxInlineLength": 20,
        }"#,
    )
    .unwrap();
    fs::write(
        root.join("custom/lang/zh-CN/common.json"),
        r#"{"save": "保存", "cancel": "取消"}"#,
    )
    .unwrap();
    fs::write(
        root.join("custom/lang/en/common.json"),
        r#"{"save": "Save", "cancel": "Cancel"}"#,
    )
    .unwrap();

    let mut store = LocaleStore::load(&root, None);
    assert!(!store.is_empty());
    assert_eq!(store.active_locale(), Some("zh-CN"));
    assert_eq!(store.config().max_inline_length, 20);
    assert_eq!(store.lookup("common.save"), Some("保存"));
    assert_eq!(store.lookup("common:save"), Some("保存"));
    assert_eq!(store.lookup("save"), Some("保存"));
    assert_eq!(
        store.all_translations("common.save"),
        vec![("zh-CN", "保存"), ("en", "Save")]
    );

    assert!(store.set_active_locale("en"));
    assert_eq!(store.lookup("common.save"), Some("Save"));

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn formats_inline_preview_with_ellipsis() {
    assert_eq!(format_inline_text("保存\n文件", 10), "保存 文件");
    assert_eq!(format_inline_text("一二三四五六七八", 5), "一二三四五…");
}

#[test]
fn vben_i18n_mage_language_path_ignored_paths_and_nested_ts_modules() {
    let root = temp_workspace("vben-mage");
    fs::create_dir_all(root.join(".vscode")).unwrap();
    fs::create_dir_all(root.join("src/locales/lang/zh-CN/pcs")).unwrap();
    fs::create_dir_all(root.join("src/locales/lang/en/pcs")).unwrap();
    fs::write(
        root.join(".vscode/settings.json"),
        r#"{
            "i18n-mage.i18nFeatures.framework": "vue-i18n",
            "i18n-mage.workspace.languagePath": "src/locales/lang",
            "i18n-mage.workspace.ignoredPaths": [
                "src/locales/lang/zh_CN.ts",
                "src/locales/lang/en_US.ts"
            ],
            "i18n-mage.i18nFeatures.namespaceStrategy": "full",
            "i18n-mage.general.displayLanguage": "zh_CN",
            "i18n-mage.translationHints.enable": true
        }"#,
    )
    .unwrap();
    // 聚合入口文件应被 ignoredPaths 跳过。
    fs::write(
        root.join("src/locales/lang/zh_CN.ts"),
        "export default { ignoredKey: '不应加载' };\n",
    )
    .unwrap();
    fs::write(
        root.join("src/locales/lang/zh-CN/pcs/agvCarrierSlot.ts"),
        r#"
            const agvCarrierSlot = {
                message: { invalidLayer: '层号必须为整数' },
                search: { filterAll: '全部' },
            };
            export default agvCarrierSlot;
        "#,
    )
    .unwrap();
    fs::write(
        root.join("src/locales/lang/en/pcs/agvCarrierSlot.ts"),
        r#"
            export default {
                message: { invalidLayer: 'Layer must be integer' },
                search: { filterAll: 'All' },
            } as const;
        "#,
    )
    .unwrap();

    let store = LocaleStore::load(&root, None);
    assert_eq!(store.active_locale(), Some("zh-CN"));
    assert_eq!(
        store.lookup("pcs.agvCarrierSlot.message.invalidLayer"),
        Some("层号必须为整数")
    );
    assert_eq!(
        store.lookup("pcs.agvCarrierSlot.search.filterAll"),
        Some("全部")
    );
    assert_eq!(store.lookup("ignoredKey"), None);

    // 即使删除 .vscode/settings.json，src/locales/lang 及其嵌套模块目录仍应自动发现。
    fs::remove_dir_all(root.join(".vscode")).unwrap();
    let auto = LocaleStore::load(&root, None);
    assert_eq!(
        auto.lookup("pcs.agvCarrierSlot.search.filterAll"),
        Some("全部")
    );

    fs::remove_dir_all(&root).unwrap();
}

#[test]
fn utf8_bom_chinese_and_truncated_inputs_never_panic() {
    let ts_sample = "\u{FEFF}/* 首页多语言配置 */\n// 首页注释\nconst 首页配置 = { a: ['首页', '设置'] };\nexport default {\n  首页: '忽略中文裸键',\n  title: '首页\\中标题',\n  arr: [首页, '次页'],\n  ok: '正常',\n};\n";
    let parsed = parse_js_export(ts_sample);
    assert_eq!(parsed.get("ok").map(String::as_str), Some("正常"));
    assert_eq!(parsed.get("title").map(String::as_str), Some("首页中标题"));

    // 任意字符边界截断都不允许 panic。
    for (idx, _) in ts_sample.char_indices() {
        let prefix = &ts_sample[..idx];
        let _ = parse_js_export(prefix);
        let _ = parse_js_or_json(prefix);
        let _ = parse_yaml(prefix);
        let mut hits = Vec::new();
        scan_line(prefix, &["t".to_owned()], &mut hits);
    }

    // 含反斜杠紧跟中文字符的调用行也不允许 panic。
    let mut hits = Vec::new();
    scan_line("t('abc\\中')", &["t".to_owned()], &mut hits);
    assert_eq!(hits.len(), 1);
}
