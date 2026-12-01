//! 前端多语言文件扫描、解析与行内翻译提示后端。
//!
//! 本 crate 保持零界面依赖，负责：
//! - 自动发现常见多语言目录并兼容读取 `.vscode/settings.json` 中的 `i18n-mage.*` 配置；
//! - 解析 JSON/JSONC、YAML 以及 JS/TS 对象导出格式的语言文件；
//! - 为编辑器热路径提供基于 `memchr` 的单行 `t('key')` 调用扫描与译文查询。

mod config;
mod discover;
mod parse;
mod scan;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

pub use config::{DEFAULT_FUNCTION_NAMES, DEFAULT_MAX_INLINE_LENGTH, L10nConfig};
pub use parse::{parse_file, parse_js_export, parse_js_or_json, parse_yaml};
pub use scan::{CallMatch, scan_line};

/// 工作区的多语言译文仓库。
#[derive(Debug, Clone, Default)]
pub struct LocaleStore {
    root: PathBuf,
    config: L10nConfig,
    locale_dirs: Vec<PathBuf>,
    locales: BTreeMap<String, HashMap<String, String>>,
    available: Vec<String>,
    active: Option<String>,
}

impl LocaleStore {
    /// 从工作区根目录自动发现并加载多语言词条。
    ///
    /// 先从 `.vscode/settings.json` 与 `.winc/i18n.json` 加载项目配置，再应用 `preferred_locale`
    /// 覆写（如用户已在状态栏手动切换显示语言）。
    pub fn load(root: &Path, preferred_locale: Option<&str>) -> Self {
        let config = L10nConfig::load_for_workspace(root);
        Self::load_with_config(root, config, preferred_locale)
    }

    /// 使用给定配置加载工作区的多语言词条。
    pub fn load_with_config(
        root: &Path,
        config: L10nConfig,
        preferred_locale: Option<&str>,
    ) -> Self {
        let (locale_dirs, locales) =
            discover::discover_and_load(root, &config.lang_paths, &config.ignored_paths);
        let mut available: Vec<String> = locales.keys().cloned().collect();
        available.sort_by(|a, b| locale_rank(a).cmp(&locale_rank(b)).then_with(|| a.cmp(b)));

        let wanted = preferred_locale.or(config.display_language.as_deref());
        let active = wanted
            .and_then(|w| match_locale(&available, w))
            .or_else(|| available.first().cloned());

        Self {
            root: root.to_path_buf(),
            config,
            locale_dirs,
            locales,
            available,
            active,
        }
    }

    /// 返回仓库对应的工作区根目录。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 返回当前生效的多语言配置。
    pub fn config(&self) -> &L10nConfig {
        &self.config
    }

    /// 返回已发现并加载的多语言目录列表（供目录监视器做热重载判定）。
    pub fn locale_dirs(&self) -> &[PathBuf] {
        &self.locale_dirs
    }

    /// 仓库中是否没有任何可用译文。
    pub fn is_empty(&self) -> bool {
        self.locales.is_empty()
    }

    /// 返回全部已加载的语言标识列表。
    pub fn available_locales(&self) -> &[String] {
        &self.available
    }

    /// 返回当前选中的显示语言标识。
    pub fn active_locale(&self) -> Option<&str> {
        self.active.as_deref()
    }

    /// 切换当前显示语言，成功匹配到已加载语言时返回 `true`。
    pub fn set_active_locale(&mut self, locale: &str) -> bool {
        if let Some(matched) = match_locale(&self.available, locale) {
            self.active = Some(matched);
            true
        } else {
            false
        }
    }

    /// 切换到下一个已加载语言，返回切换后的语言标识。
    pub fn cycle_active_locale(&mut self) -> Option<&str> {
        if self.available.is_empty() {
            return None;
        }
        let next = match self
            .active
            .as_deref()
            .and_then(|cur| self.available.iter().position(|l| l == cur))
        {
            Some(i) => (i + 1) % self.available.len(),
            None => 0,
        };
        self.active = Some(self.available[next].clone());
        self.active.as_deref()
    }

    /// 在当前显示语言中查询 `key` 对应的译文。
    ///
    /// 自动兼容 `namespace:key` 写法（依次尝试原 key、`namespace.key` 与去掉前缀后的 `key`）。
    pub fn lookup(&self, key: &str) -> Option<&str> {
        let locale = self.active.as_deref()?;
        let map = self.locales.get(locale)?;
        lookup_in_map(map, key)
    }

    /// 返回 `key` 在所有已加载语言中的译文列表（当前显示语言排在首位）。
    pub fn all_translations(&self, key: &str) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        if let Some(active) = self.active.as_deref()
            && let Some(map) = self.locales.get(active)
            && let Some(val) = lookup_in_map(map, key)
        {
            out.push((active, val));
        }
        for locale in &self.available {
            if self.active.as_deref() == Some(locale.as_str()) {
                continue;
            }
            if let Some(map) = self.locales.get(locale)
                && let Some(val) = lookup_in_map(map, key)
            {
                out.push((locale.as_str(), val));
            }
        }
        out
    }

    /// 判断变更路径 `path` 是否与已加载的语言目录或项目配置有关。
    pub fn affects_path(&self, path: &Path) -> bool {
        if self.locale_dirs.iter().any(|dir| path.starts_with(dir)) {
            return true;
        }
        path == self.root.join(".vscode/settings.json") || path == self.root.join(".winc/i18n.json")
    }

    /// 将译文按 `max_chars` 截断为单行预览文本（换行替换为空格，超长加 `…`）。
    pub fn format_inline(&self, text: &str) -> String {
        format_inline_text(text, self.config.max_inline_length)
    }
}

/// 将任意译文整理为单行预览文本，并在超过 `max_chars` 个字符时以 `…` 截断。
pub fn format_inline_text(text: &str, max_chars: usize) -> String {
    let limit = max_chars.max(4);
    let mut out = String::new();
    let mut count = 0usize;
    let mut prev_space = false;

    for ch in text.chars() {
        let ch = if ch == '\n' || ch == '\r' || ch == '\t' {
            ' '
        } else {
            ch
        };
        if ch == ' ' {
            if prev_space || out.is_empty() {
                continue;
            }
            prev_space = true;
        } else {
            prev_space = false;
        }
        if count >= limit {
            out.push('…');
            return out;
        }
        out.push(ch);
        count += 1;
    }
    out
}

fn lookup_in_map<'a>(map: &'a HashMap<String, String>, key: &str) -> Option<&'a str> {
    if let Some(v) = map.get(key) {
        return Some(v.as_str());
    }
    if let Some((ns, rest)) = key.split_once(':') {
        let dotted = format!("{ns}.{rest}");
        if let Some(v) = map.get(&dotted) {
            return Some(v.as_str());
        }
        if let Some(v) = map.get(rest) {
            return Some(v.as_str());
        }
    }
    None
}

fn match_locale(available: &[String], wanted: &str) -> Option<String> {
    let norm = normalize_locale(wanted);
    if let Some(exact) = available.iter().find(|l| normalize_locale(l) == norm) {
        return Some(exact.clone());
    }
    let primary = norm.split('-').next().unwrap_or(&norm);
    available
        .iter()
        .find(|l| normalize_locale(l).split('-').next() == Some(primary))
        .cloned()
}

fn normalize_locale(s: &str) -> String {
    s.trim().replace('_', "-").to_ascii_lowercase()
}

fn locale_rank(name: &str) -> u8 {
    let norm = normalize_locale(name);
    if norm == "zh-cn" || norm == "zh-hans" || norm == "zh" {
        0
    } else if norm.starts_with("zh") {
        1
    } else if norm == "en-us" || norm == "en" {
        2
    } else if norm.starts_with("en") {
        3
    } else {
        4
    }
}
