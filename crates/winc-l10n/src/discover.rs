//! 自动发现项目中的多语言目录并加载 JSON / YAML / JS / TS 语言文件。

use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use crate::parse::parse_file;

/// 常见的前端多语言目录候选（按优先级排列）。
const CANDIDATE_DIRS: &[&str] = &[
    "src/locales/lang",
    "src/locales/langs",
    "src/locales",
    "src/locale",
    "src/i18n/locales",
    "src/i18n/lang",
    "src/i18n/langs",
    "src/i18n",
    "src/lang",
    "src/langs",
    "src/languages",
    "src/messages",
    "src/assets/locales",
    "src/assets/i18n",
    "locales/lang",
    "locales/langs",
    "locales",
    "locale",
    "i18n/locales",
    "i18n/lang",
    "i18n",
    "lang",
    "langs",
    "public/locales",
    "app/locales",
    "app/i18n",
];

/// 回退扫描时跳过的构建/依赖目录名。
const SKIP_SCAN_DIRS: &[&str] = &[
    "node_modules",
    "dist",
    "build",
    "out",
    "target",
    "vendor",
    "coverage",
    "__pycache__",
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
    ignored_paths: &[PathBuf],
) -> (Vec<PathBuf>, BTreeMap<String, HashMap<String, String>>) {
    let mut dirs = Vec::new();
    for dir in explicit_dirs {
        if dir.is_dir() && !is_ignored(dir, ignored_paths) && !dirs.contains(dir) {
            dirs.push(dir.clone());
        }
    }
    if dirs.is_empty() {
        for rel in CANDIDATE_DIRS {
            let candidate = root.join(rel);
            if candidate.is_dir()
                && !is_ignored(&candidate, ignored_paths)
                && looks_like_locale_dir(&candidate, ignored_paths)
            {
                dirs.push(candidate);
            }
        }
    }
    // 兜底：兼容 monorepo（如 `apps/web-antd/src/locales/langs`）浅层自动发现。
    if dirs.is_empty() {
        scan_workspace_for_locale_dirs(root, ignored_paths, 0, &mut dirs);
    }

    let mut locales: BTreeMap<String, HashMap<String, String>> = BTreeMap::new();
    for dir in &dirs {
        load_locale_dir(dir, ignored_paths, &mut locales);
    }
    locales.retain(|_, entries| !entries.is_empty());
    (dirs, locales)
}

fn scan_workspace_for_locale_dirs(
    dir: &Path,
    ignored: &[PathBuf],
    depth: usize,
    out: &mut Vec<PathBuf>,
) {
    if depth > 4 || out.len() >= 4 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut subdirs: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    subdirs.sort();

    for sub in subdirs {
        let Some(name) = sub.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if name.starts_with('.') || SKIP_SCAN_DIRS.contains(&name) || is_ignored(&sub, ignored) {
            continue;
        }
        let lower = name.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "locales" | "locale" | "i18n" | "lang" | "langs" | "languages"
        ) && looks_like_locale_dir(&sub, ignored)
        {
            if !out.contains(&sub) {
                out.push(sub);
            }
            continue;
        }
        scan_workspace_for_locale_dirs(&sub, ignored, depth + 1, out);
    }
}

fn looks_like_locale_dir(dir: &Path, ignored: &[PathBuf]) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_ignored(&path, ignored) {
            continue;
        }
        if path.is_file()
            && is_locale_file(&path)
            && !is_index_stem(&path)
            && looks_like_locale_name(path.file_stem().and_then(|s| s.to_str()).unwrap_or(""))
        {
            return true;
        }
        if path.is_dir() {
            let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
            if looks_like_locale_name(name) && dir_has_locale_files(&path, ignored, 0) {
                return true;
            }
        }
    }
    false
}

fn dir_has_locale_files(dir: &Path, ignored: &[PathBuf], depth: usize) -> bool {
    if depth > 5 {
        return false;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_ignored(&path, ignored) {
            continue;
        }
        if path.is_file() && is_locale_file(&path) {
            return true;
        }
        if path.is_dir()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|n| !n.starts_with('.'))
            && dir_has_locale_files(&path, ignored, depth + 1)
        {
            return true;
        }
    }
    false
}

fn load_locale_dir(
    dir: &Path,
    ignored: &[PathBuf],
    locales: &mut BTreeMap<String, HashMap<String, String>>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if is_ignored(&path, ignored) {
            continue;
        }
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
            load_nested_locale_dir(&path, "", ignored, target);
        }
    }
}

fn load_nested_locale_dir(
    dir: &Path,
    ns_prefix: &str,
    ignored: &[PathBuf],
    target: &mut HashMap<String, String>,
) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        if is_ignored(&path, ignored) {
            continue;
        }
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
            load_nested_locale_dir(&path, &next_prefix, ignored, target);
        }
    }
}

fn is_ignored(path: &Path, ignored: &[PathBuf]) -> bool {
    if ignored.is_empty() {
        return false;
    }
    let norm = normalize_path_str(path);
    ignored.iter().any(|ig| {
        if path == ig || path.starts_with(ig) {
            return true;
        }
        let ig_norm = normalize_path_str(ig);
        norm == ig_norm
            || norm
                .strip_prefix(&ig_norm)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

fn normalize_path_str(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let trimmed = s.trim_end_matches('/');
    if cfg!(windows) {
        trimmed.to_ascii_lowercase()
    } else {
        trimmed.to_owned()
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
