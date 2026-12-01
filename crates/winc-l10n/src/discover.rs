//! 自动发现项目中的多语言目录并加载 JSON / YAML / JS / TS 语言文件。

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::parse::parse_file;

/// 常见的前端多语言目录候选（按优先级排列）。
const CANDIDATE_DIRS: &[&str] = &[
    "src/locales",
    "src/locale",
    "src/i18n",
    "src/i18n/locales",
    "src/i18n/lang",
    "src/lang",
    "src/langs",
    "src/languages",
    "src/assets/locales",
    "src/assets/i18n",
    "locales",
    "locale",
    "i18n",
    "i18n/locales",
    "lang",
    "langs",
    "public/locales",
    "app/locales",
    "app/i18n",
];

/// 支持解析的多语言文件扩展名。
const LOCALE_EXTS: &[&str] = &[
    "json", "jsonc", "json5", "yaml", "yml", "js", "mjs", "cjs", "ts", "mts", "cts",
];

/// 单文件最大解析字节数（4 MiB），防止误扫到超大打包产物。
const MAX_LOCALE_FILE_BYTES: u64 = 4 * 1024 * 1024;

/// 发现并加载工作区的多语言目录与词条。
pub(crate) fn discover_and_load(
    root: &Path,
    explicit_dirs: &[PathBuf],
) -> (Vec<PathBuf>, BTreeMap<String, HashMap<String, String>>) {
    let mut dirs = Vec::new();
    for dir in explicit_dirs {
        if dir.is_dir() && !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    if dirs.is_empty() {
        for rel in CANDIDATE_DIRS {
            let candidate = root.join(rel);
            if candidate.is_dir() && looks_like_locale_dir(&candidate) {
                dirs.push(candidate);
            }
        }
    }

    let mut locales: BTreeMap<String, HashMap<String, String>> = BTreeMap::new();
    for dir in &dirs {
        load_locale_dir(dir, &mut locales);
    }
    locales.retain(|_, entries| !entries.is_empty());
    (dirs, locales)
}

fn looks_like_locale_dir(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file()
            && is_locale_file(&path)
            && !is_index_stem(&path)
            && looks_like_locale_name(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
        {
            return true;
        }
        if path.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if looks_like_locale_name(name) && dir_has_locale_files(&path) {
                return true;
            }
        }
    }
    false
}

fn dir_has_locale_files(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries
        .flatten()
        .any(|e| e.path().is_file() && is_locale_file(&e.path()))
}

fn load_locale_dir(dir: &Path, locales: &mut BTreeMap<String, HashMap<String, String>>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if path.is_file() {
            if !is_locale_file(&path) || is_index_stem(&path) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !looks_like_locale_name(stem) {
                continue;
            }
            let parsed = read_and_parse(&path);
            if !parsed.is_empty() {
                locales.entry(stem.to_owned()).or_default().extend(parsed);
            }
        } else if path.is_dir() {
            let Some(locale_name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if locale_name.starts_with('.') || !looks_like_locale_name(locale_name) {
                continue;
            }
            let target = locales.entry(locale_name.to_owned()).or_default();
            load_nested_locale_dir(&path, "", target);
        }
    }
}

fn load_nested_locale_dir(dir: &Path, ns_prefix: &str, target: &mut HashMap<String, String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if path.is_file() {
            if !is_locale_file(&path) {
                continue;
            }
            let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let parsed = read_and_parse(&path);
            if parsed.is_empty() {
                continue;
            }
            let ns = if stem.eq_ignore_ascii_case("index") {
                ns_prefix.to_owned()
            } else if ns_prefix.is_empty() {
                stem.to_owned()
            } else {
                format!("{ns_prefix}.{stem}")
            };
            for (k, v) in parsed {
                if !ns.is_empty() {
                    target.insert(format!("{ns}.{k}"), v.clone());
                    target.entry(k).or_insert(v);
                } else {
                    target.insert(k, v);
                }
            }
        } else if path.is_dir() {
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            let next_prefix = if ns_prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{ns_prefix}.{name}")
            };
            load_nested_locale_dir(&path, &next_prefix, target);
        }
    }
}

fn read_and_parse(path: &Path) -> HashMap<String, String> {
    let Ok(meta) = fs::metadata(path) else {
        return HashMap::new();
    };
    if meta.len() > MAX_LOCALE_FILE_BYTES {
        return HashMap::new();
    }
    let Some(ext) = path.extension().and_then(|s| s.to_str()) else {
        return HashMap::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return HashMap::new();
    };
    parse_file(&ext.to_ascii_lowercase(), &text)
}

fn is_locale_file(path: &Path) -> bool {
    path.extension()
        .and_then(|s| s.to_str())
        .is_some_and(|ext| LOCALE_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
}

fn is_index_stem(path: &Path) -> bool {
    path.file_stem()
        .and_then(|s| s.to_str())
        .is_some_and(|s| s.eq_ignore_ascii_case("index"))
}

/// 判断目录名或文件名是否像语言标签（如 `zh`、`zh-CN`、`zh_CN`、`en`、`en-US`、`ja`、`ko`）。
pub(crate) fn looks_like_locale_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split(['-', '_']).collect();
    if parts.is_empty() || parts.len() > 3 {
        return false;
    }
    let lang = parts[0];
    if !(2..=3).contains(&lang.len()) || !lang.bytes().all(|b| b.is_ascii_alphabetic()) {
        return false;
    }
    // 排除常见源码目录/文件名误判（如 `src`、`lib`、`app`、`api`、`env`、`key`、`css`）。
    let lower = lang.to_ascii_lowercase();
    if parts.len() == 1
        && matches!(
            lower.as_str(),
            "src"
                | "lib"
                | "app"
                | "api"
                | "env"
                | "key"
                | "css"
                | "doc"
                | "img"
                | "log"
                | "tmp"
                | "bin"
                | "out"
                | "pkg"
                | "mod"
                | "vue"
                | "jsx"
                | "tsx"
                | "mjs"
                | "cjs"
                | "yml"
                | "xml"
                | "svg"
                | "png"
                | "map"
                | "d"
                | "js"
                | "ts"
                | "md"
        )
    {
        return false;
    }
    for part in &parts[1..] {
        if !(2..=4).contains(&part.len()) || !part.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return false;
        }
    }
    true
}
