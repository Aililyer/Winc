//! 读取项目中的多语言配置：兼容 `.vscode/settings.json` 中的 `i18n-mage.*` 配置，
//! 并支持 `.winc/i18n.json` 覆盖。

use std::fs;
use std::path::{Path, PathBuf};

/// 默认识别的国际化翻译函数名。
pub const DEFAULT_FUNCTION_NAMES: &[&str] = &[
    "t",
    "$t",
    "i18n.t",
    "i18next.t",
    "translate",
    "formatMessage",
];

/// 默认行内替换显示的最大字符数。
pub const DEFAULT_MAX_INLINE_LENGTH: usize = 30;

/// 多语言行内提示的解析与匹配配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct L10nConfig {
    /// 显式指定的语言文件目录（相对或绝对路径）；为空时自动扫描常见目录。
    pub lang_paths: Vec<PathBuf>,
    /// 需忽略的语言文件或目录路径（对应 `i18n-mage.workspace.ignoredPaths`）。
    pub ignored_paths: Vec<PathBuf>,
    /// 期望显示的语言标识（如 `zh-CN`、`zh_CN`、`en`）。
    pub display_language: Option<String>,
    /// 识别的翻译函数名列表（如 `t`、`$t`、`i18n.t`）。
    pub function_names: Vec<String>,
    /// 行内视觉替换时的最大显示字符数（超出后以省略号截断）。
    pub max_inline_length: usize,
    /// 项目配置中是否启用行内翻译提示（对应 `i18n-mage.translationHints.enable`，默认为开）。
    pub enabled: bool,
}

impl Default for L10nConfig {
    fn default() -> Self {
        Self {
            lang_paths: Vec::new(),
            ignored_paths: Vec::new(),
            display_language: None,
            function_names: DEFAULT_FUNCTION_NAMES
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            max_inline_length: DEFAULT_MAX_INLINE_LENGTH,
            enabled: true,
        }
    }
}

impl L10nConfig {
    /// 从工作区根目录读取配置：先读 `.vscode/settings.json` 中的 `i18n-mage.*` /
    /// `i18n-ally.*` 项，再用 `.winc/i18n.json` 覆盖（若存在）。
    pub fn load_for_workspace(root: &Path) -> Self {
        let mut cfg = Self::default();
        if let Ok(text) = fs::read_to_string(root.join(".vscode/settings.json")) {
            cfg.apply_vscode_settings(root, &text);
        }
        if let Ok(text) = fs::read_to_string(root.join(".winc/i18n.json")) {
            cfg.apply_winc_config(root, &text);
        }
        cfg
    }

    /// 解析 `.vscode/settings.json`（支持 JSONC 注释与尾随逗号）中的 `i18n-mage.*` 与
    /// `i18n-ally.*` 配置。
    pub fn apply_vscode_settings(&mut self, root: &Path, text: &str) {
        let map = crate::parse::parse_js_or_json(text);
        for key in [
            "i18n-mage.workspace.languagePath",
            "i18n-mage.workspace.langPath",
            "i18n-mage.languagePath",
            "i18n-mage.langPath",
            "i18n-ally.localesPaths",
        ] {
            if let Some(path) = map.get(key) {
                push_unique_path(&mut self.lang_paths, root, path);
            }
            if let Some(paths) = extract_json_string_array(text, key) {
                for path in paths {
                    push_unique_path(&mut self.lang_paths, root, &path);
                }
            }
        }
        for key in [
            "i18n-mage.workspace.ignoredPaths",
            "i18n-mage.workspace.ignoredDirectories",
            "i18n-mage.ignoredPaths",
        ] {
            if let Some(paths) = extract_json_string_array(text, key) {
                for path in paths {
                    push_unique_path(&mut self.ignored_paths, root, &path);
                }
            }
        }
        for key in [
            "i18n-mage.general.displayLanguage",
            "i18n-mage.displayLanguage",
            "i18n-ally.displayLanguage",
        ] {
            if let Some(lang) = map.get(key).filter(|s| !s.trim().is_empty()) {
                self.display_language = Some(lang.trim().to_owned());
            }
        }
        if self.display_language.is_none()
            && let Some(lang) = map
                .get("i18n-mage.translationServices.referenceLanguage")
                .filter(|s| !s.trim().is_empty())
        {
            self.display_language = Some(lang.trim().to_owned());
        }
        if let Some(enable) = extract_json_bool(text, "i18n-mage.translationHints.enable") {
            self.enabled = enable;
        }
        if let Some(n) = extract_json_number(text, "i18n-mage.translationHints.maxLength")
            .or_else(|| extract_json_number(text, "i18n-mage.writeRules.maxInlineLength"))
            .or_else(|| extract_json_number(text, "i18n-mage.maxInlineLength"))
            && n >= 4
        {
            self.max_inline_length = n;
        }
        if let Some(names) =
            extract_json_string_array(text, "i18n-mage.matchRules.translationFunctionNames")
                .or_else(|| extract_json_string_array(text, "i18n-mage.translationFunctionNames"))
            && !names.is_empty()
        {
            self.function_names = names;
        }
    }

    /// 解析 `.winc/i18n.json` 中的项目级覆盖配置。
    pub fn apply_winc_config(&mut self, root: &Path, text: &str) {
        let map = crate::parse::parse_js_or_json(text);
        if let Some(path) = map
            .get("languagePath")
            .or_else(|| map.get("langPath"))
            .filter(|s| !s.trim().is_empty())
        {
            self.lang_paths = vec![resolve_path(root, path)];
        }
        if let Some(paths) = extract_json_string_array(text, "langPaths")
            .or_else(|| extract_json_string_array(text, "languagePaths"))
            && !paths.is_empty()
        {
            self.lang_paths = paths
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|p| resolve_path(root, p))
                .collect();
        }
        if let Some(paths) = extract_json_string_array(text, "ignoredPaths") {
            self.ignored_paths = paths
                .iter()
                .filter(|s| !s.trim().is_empty())
                .map(|p| resolve_path(root, p))
                .collect();
        }
        if let Some(lang) = map.get("displayLanguage").filter(|s| !s.trim().is_empty()) {
            self.display_language = Some(lang.trim().to_owned());
        }
        if let Some(enable) = extract_json_bool(text, "enabled") {
            self.enabled = enable;
        }
        if let Some(n) = extract_json_number(text, "maxInlineLength")
            && n >= 4
        {
            self.max_inline_length = n;
        }
        if let Some(names) = extract_json_string_array(text, "functionNames")
            && !names.is_empty()
        {
            self.function_names = names;
        }
    }
}

fn push_unique_path(list: &mut Vec<PathBuf>, root: &Path, raw: &str) {
    if raw.trim().is_empty() {
        return;
    }
    let resolved = resolve_path(root, raw);
    if !list.contains(&resolved) {
        list.push(resolved);
    }
}

fn resolve_path(root: &Path, raw: &str) -> PathBuf {
    let trimmed = raw.trim();
    let p = Path::new(trimmed);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        root.join(p)
    }
}

fn find_json_key_value<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let quoted = format!("\"{key}\"");
    let idx = text.find(&quoted)?;
    let after = &text[idx + quoted.len()..];
    let colon = after.find(':')?;
    Some(after[colon + 1..].trim_start())
}

fn extract_json_bool(text: &str, key: &str) -> Option<bool> {
    let rest = find_json_key_value(text, key)?;
    if rest.starts_with("true") {
        Some(true)
    } else if rest.starts_with("false") {
        Some(false)
    } else {
        None
    }
}

fn extract_json_number(text: &str, key: &str) -> Option<usize> {
    let rest = find_json_key_value(text, key)?;
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn extract_json_string_array(text: &str, key: &str) -> Option<Vec<String>> {
    let rest = find_json_key_value(text, key)?;
    if !rest.starts_with('[') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut pos = 1;
    let mut out = Vec::new();
    while pos < bytes.len() {
        let b = bytes[pos];
        if b == b']' {
            return Some(out);
        }
        if b == b'"' || b == b'\'' {
            let quote = b;
            pos += 1;
            let start = pos;
            while pos < bytes.len() {
                if bytes[pos] == b'\\' {
                    pos += 1;
                    if pos < bytes.len() {
                        pos += 1;
                        while pos < bytes.len() && (bytes[pos] & 0b1100_0000) == 0b1000_0000 {
                            pos += 1;
                        }
                    }
                    continue;
                }
                if bytes[pos] == quote {
                    if let Some(raw) = rest.get(start..pos) {
                        out.push(crate::parse::unescape_string(raw));
                    }
                    pos += 1;
                    break;
                }
                pos += 1;
            }
        } else {
            pos += 1;
        }
    }
    None
}
