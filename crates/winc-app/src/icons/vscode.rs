//! 精选 `vscode-icons` 彩色 SVG 文件与目录图标：构建期按图标独立 deflate 压缩，
//! 运行时按需解压、使用 `winc_preview::svg` 光栅化并按 `(图标, 物理像素尺寸)` 缓存 RGBA。

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use cpui_render::{Frame, Rect};
use winc_config::FileIconStyle;
use winc_preview::image::Pixels;

/// 压缩打包后的精选 `vscode-icons` 数据（见 `assets/vscode-icons.pack`）。
const PACK: &[u8] = include_bytes!("../../assets/vscode-icons.pack");

/// 彩色文件/目录图标的逻辑绘制边长（逻辑像素）。
const ICON_SIZE: f32 = 15.0;

thread_local! {
    static CURRENT_STYLE: Cell<FileIconStyle> = const { Cell::new(FileIconStyle::VsCode) };
}

/// 在作用域内切换当前线程绘制使用的文件图标风格（由每帧渲染入口设置）。
pub fn with_file_icon_style<R>(style: FileIconStyle, f: impl FnOnce() -> R) -> R {
    CURRENT_STYLE.with(|cell| {
        let prev = cell.replace(style);
        let result = f();
        cell.set(prev);
        result
    })
}

/// 返回当前线程生效的文件图标风格。
pub fn current_file_icon_style() -> FileIconStyle {
    CURRENT_STYLE.with(Cell::get)
}

/// 打包在 `vscode-icons.pack` 中的精选图标序号，顺序必须与打包脚本严格一致。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
#[allow(dead_code)]
pub(crate) enum VsIcon {
    DefaultFile = 0,
    DefaultFolder = 1,
    DefaultFolderOpened = 2,
    Html = 3,
    Css = 4,
    Scss = 5,
    Less = 6,
    Js = 7,
    Ts = 8,
    Dts = 9,
    ReactJs = 10,
    ReactTs = 11,
    Vue = 12,
    Svelte = 13,
    Astro = 14,
    Angular = 15,
    Next = 16,
    Nuxt = 17,
    Vite = 18,
    Webpack = 19,
    Rollup = 20,
    Babel = 21,
    Tailwind = 22,
    Postcss = 23,
    Eslint = 24,
    Prettier = 25,
    Stylelint = 26,
    Tsconfig = 27,
    Jsconfig = 28,
    Jest = 29,
    Vitest = 30,
    Cypress = 31,
    Playwright = 32,
    Storybook = 33,
    Graphql = 34,
    Wasm = 35,
    Npm = 36,
    Node = 37,
    Yarn = 38,
    Pnpm = 39,
    Bun = 40,
    Cargo = 41,
    Poetry = 42,
    Pip = 43,
    Gradle = 44,
    Maven = 45,
    Composer = 46,
    Cmake = 47,
    Bazel = 48,
    Rust = 49,
    RustLight = 50,
    Go = 51,
    GoPackage = 52,
    Python = 53,
    Java = 54,
    Kotlin = 55,
    C = 56,
    Cpp = 57,
    CHeader = 58,
    CppHeader = 59,
    Csharp = 60,
    Swift = 61,
    Dart = 62,
    Ruby = 63,
    Php = 64,
    Lua = 65,
    Zig = 66,
    Scala = 67,
    Elixir = 68,
    Haskell = 69,
    R = 70,
    Julia = 71,
    Perl = 72,
    Groovy = 73,
    Shell = 74,
    Powershell = 75,
    Bat = 76,
    Sql = 77,
    Sqlite = 78,
    Protobuf = 79,
    Terraform = 80,
    Tex = 81,
    Json = 82,
    Json5 = 83,
    Yaml = 84,
    Toml = 85,
    Xml = 86,
    Ini = 87,
    Dotenv = 88,
    Editorconfig = 89,
    Markdown = 90,
    Mdx = 91,
    Text = 92,
    Log = 93,
    Pdf = 94,
    Word = 95,
    Excel = 96,
    Csv = 97,
    License = 98,
    Readme = 99,
    Git = 100,
    Docker = 101,
    Nginx = 102,
    Prisma = 103,
    Key = 104,
    Cert = 105,
    Config = 106,
    Binary = 107,
    Image = 108,
    Svg = 109,
    Audio = 110,
    Video = 111,
    Font = 112,
    Zip = 113,
    Db = 114,
    Diff = 115,
    Poedit = 116,
    FolderSrc = 117,
    FolderSrcOpened = 118,
    FolderComponent = 119,
    FolderComponentOpened = 120,
    FolderAsset = 121,
    FolderAssetOpened = 122,
    FolderImages = 123,
    FolderImagesOpened = 124,
    FolderLocale = 125,
    FolderLocaleOpened = 126,
    FolderPublic = 127,
    FolderPublicOpened = 128,
    FolderDist = 129,
    FolderDistOpened = 130,
    FolderNode = 131,
    FolderNodeOpened = 132,
    FolderTest = 133,
    FolderTestOpened = 134,
    FolderGit = 135,
    FolderGitOpened = 136,
    FolderGithub = 137,
    FolderGithubOpened = 138,
    FolderVscode = 139,
    FolderVscodeOpened = 140,
    FolderDocs = 141,
    FolderDocsOpened = 142,
    FolderConfig = 143,
    FolderConfigOpened = 144,
    FolderView = 145,
    FolderViewOpened = 146,
    FolderApi = 147,
    FolderApiOpened = 148,
    FolderHook = 149,
    FolderHookOpened = 150,
    FolderStyle = 151,
    FolderStyleOpened = 152,
    FolderScript = 153,
    FolderScriptOpened = 154,
    FolderTools = 155,
    FolderToolsOpened = 156,
    FolderPackage = 157,
    FolderPackageOpened = 158,
    FolderPlugin = 159,
    FolderPluginOpened = 160,
    FolderRoute = 161,
    FolderRouteOpened = 162,
    FolderTheme = 163,
    FolderThemeOpened = 164,
    FolderTypings = 165,
    FolderTypingsOpened = 166,
    FolderHelper = 167,
    FolderHelperOpened = 168,
    FolderModel = 169,
    FolderModelOpened = 170,
    FolderDocker = 171,
    FolderDockerOpened = 172,
    FolderDb = 173,
    FolderDbOpened = 174,
    FolderFonts = 175,
    FolderFontsOpened = 176,
    FolderServer = 177,
    FolderServerOpened = 178,
    FolderClient = 179,
    FolderClientOpened = 180,
    FolderApp = 181,
    FolderAppOpened = 182,
}

#[cfg(test)]
impl VsIcon {
    /// 打包资源中的图标总数。
    pub const COUNT: u16 = 183;
}

type CacheKey = (u16, u16);

fn cache() -> &'static Mutex<HashMap<CacheKey, Arc<Pixels>>> {
    static CACHE: OnceLock<Mutex<HashMap<CacheKey, Arc<Pixels>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 从压缩包读取并解压单个图标的 SVG 文本。
fn decompress_svg(index: u16) -> Option<String> {
    if PACK.len() < 6 || &PACK[..4] != b"VSIC" {
        return None;
    }
    let count = u16::from_le_bytes([PACK[4], PACK[5]]);
    if index >= count {
        return None;
    }
    let entry_at = 6 + usize::from(index) * 8;
    if entry_at + 8 > PACK.len() {
        return None;
    }
    let offset = u32::from_le_bytes(PACK[entry_at..entry_at + 4].try_into().ok()?) as usize;
    let len = u32::from_le_bytes(PACK[entry_at + 4..entry_at + 8].try_into().ok()?) as usize;
    let slice = PACK.get(offset..offset + len)?;
    let raw = miniz_oxide::inflate::decompress_to_vec(slice).ok()?;
    String::from_utf8(raw).ok()
}

/// 按物理像素尺寸懒光栅化并缓存指定图标。
pub(crate) fn rasterize(icon: VsIcon, size_px: u32) -> Option<Arc<Pixels>> {
    let size = size_px.clamp(8, 64) as u16;
    let key = (icon as u16, size);
    if let Ok(guard) = cache().lock()
        && let Some(hit) = guard.get(&key)
    {
        return Some(Arc::clone(hit));
    }
    let svg = decompress_svg(icon as u16)?;
    let pic = winc_preview::svg::load(&svg, None, None).ok()?;
    let pixels = Arc::new(pic.render(u32::from(size), u32::from(size)));
    if let Ok(mut guard) = cache().lock() {
        guard.insert(key, Arc::clone(&pixels));
    }
    Some(pixels)
}

/// 绘制彩色文件图标，垂直中心在 `cy`，返回是否绘制成功。
pub fn draw_file(
    frame: &mut Frame<'_>,
    (x, cy): (f32, f32),
    file_name: &str,
    dark: bool,
    clip: Rect,
) -> bool {
    let scale = frame.scale();
    let size_px = (ICON_SIZE * scale).round().clamp(12.0, 64.0) as u32;
    let icon = match_file_icon(file_name, dark);
    let Some(pixels) = rasterize(icon, size_px) else {
        return false;
    };
    let left = ((x + (super::FILE_WIDTH - ICON_SIZE) * 0.5) * scale).round() / scale;
    let top = ((cy - ICON_SIZE * 0.5) * scale).round() / scale;
    frame.pixels((left, top), pixels.width, pixels.height, &pixels.rgba, clip);
    true
}

/// 绘制彩色目录图标（含语义文件夹与展开/收起状态），返回是否绘制成功。
pub fn draw_folder(
    frame: &mut Frame<'_>,
    (x, y): (f32, f32),
    folder_name: &str,
    open: bool,
    clip: Rect,
) -> bool {
    let scale = frame.scale();
    let size_px = (ICON_SIZE * scale).round().clamp(12.0, 64.0) as u32;
    let icon = match_folder_icon(folder_name, open);
    let Some(pixels) = rasterize(icon, size_px) else {
        return false;
    };
    let left = (x * scale).round() / scale;
    let top = ((y - 1.5) * scale).round() / scale;
    frame.pixels((left, top), pixels.width, pixels.height, &pixels.rgba, clip);
    true
}

fn lower_cow(name: &str) -> Cow<'_, str> {
    if name.bytes().any(|b| b.is_ascii_uppercase()) {
        Cow::Owned(name.to_ascii_lowercase())
    } else {
        Cow::Borrowed(name)
    }
}

/// 按文件名与扩展名匹配对应的 `vscode-icons` 图标（零堆分配热路径）。
pub fn match_file_icon(name: &str, dark: bool) -> VsIcon {
    use VsIcon::*;
    let lowered = lower_cow(name);
    let lower: &str = &lowered;

    // 1. 精确文件名与工具配置文件。
    match lower {
        "package.json" | "package-lock.json" | "npm-shrinkwrap.json" | ".npmrc" | ".npmignore" => {
            return Npm;
        }
        "yarn.lock" | ".yarnrc" | ".yarnrc.yml" => return Yarn,
        "pnpm-lock.yaml" | "pnpm-workspace.yaml" | ".pnpmfile.cjs" => return Pnpm,
        "bun.lock" | "bun.lockb" | "bunfig.toml" => return Bun,
        ".nvmrc" | ".node-version" => return Node,
        "cargo.toml" | "cargo.lock" => return Cargo,
        "go.mod" | "go.sum" | "go.work" | "go.work.sum" => return GoPackage,
        "pyproject.toml" | "poetry.lock" => return Poetry,
        "requirements.txt" | "pipfile" | "pipfile.lock" => return Pip,
        "composer.json" | "composer.lock" => return Composer,
        "cmakelists.txt" => return Cmake,
        "pom.xml" => return Maven,
        "build.gradle"
        | "build.gradle.kts"
        | "settings.gradle"
        | "settings.gradle.kts"
        | "gradlew" => return Gradle,
        "build" | "build.bazel" | "workspace" | "workspace.bazel" | "module.bazel" => return Bazel,
        "dockerfile" | "containerfile" | ".dockerignore" => return Docker,
        ".gitignore" | ".gitattributes" | ".gitmodules" | ".gitkeep" | ".gitconfig"
        | ".mailmap" => return Git,
        ".editorconfig" => return Editorconfig,
        ".env" => return Dotenv,
        "tsconfig.json"
        | "tsconfig.app.json"
        | "tsconfig.node.json"
        | "tsconfig.build.json"
        | "tsconfig.base.json" => return Tsconfig,
        "jsconfig.json" => return Jsconfig,
        "angular.json" => return Angular,
        "makefile" | "gnumakefile" | "justfile" => return Shell,
        "nginx.conf" => return Nginx,
        "schema.prisma" => return Prisma,
        "license" | "license.md" | "license.txt" | "copying" | "unlicense" => return License,
        "readme" | "readme.md" | "readme.txt" => return Readme,
        _ => {}
    }

    // 2. 前缀 / 复合配置文件名。
    if lower.starts_with(".env.") || lower.ends_with(".env") {
        return Dotenv;
    }
    if lower.starts_with("dockerfile.")
        || lower.ends_with(".dockerfile")
        || ((lower.starts_with("docker-compose") || lower.starts_with("compose."))
            && (lower.ends_with(".yml") || lower.ends_with(".yaml")))
    {
        return Docker;
    }
    if lower.starts_with("readme.") || lower.starts_with("readme-") || lower.starts_with("readme_")
    {
        return Readme;
    }
    if lower.starts_with("license.")
        || lower.starts_with("license-")
        || lower.starts_with("license_")
    {
        return License;
    }
    if lower.starts_with("vite.config.") {
        return Vite;
    }
    if lower.starts_with("vitest.config.") {
        return Vitest;
    }
    if lower.starts_with("webpack.config.") || lower.starts_with("webpack.") {
        return Webpack;
    }
    if lower.starts_with("rollup.config.") {
        return Rollup;
    }
    if lower.starts_with("babel.config.") || lower.starts_with(".babelrc") {
        return Babel;
    }
    if lower.starts_with("tailwind.config.") {
        return Tailwind;
    }
    if lower.starts_with("postcss.config.") || lower == ".postcssrc" {
        return Postcss;
    }
    if lower.starts_with("eslint.config.")
        || lower.starts_with(".eslintrc")
        || lower == ".eslintignore"
    {
        return Eslint;
    }
    if lower.starts_with("prettier.config.")
        || lower.starts_with(".prettierrc")
        || lower == ".prettierignore"
    {
        return Prettier;
    }
    if lower.starts_with("stylelint.config.") || lower.starts_with(".stylelintrc") {
        return Stylelint;
    }
    if lower.starts_with("next.config.") {
        return Next;
    }
    if lower.starts_with("nuxt.config.") {
        return Nuxt;
    }
    if lower.starts_with("jest.config.") {
        return Jest;
    }
    if lower.starts_with("cypress.config.") {
        return Cypress;
    }
    if lower.starts_with("playwright.config.") {
        return Playwright;
    }
    if lower.starts_with("tsconfig.") && lower.ends_with(".json") {
        return Tsconfig;
    }
    if lower.ends_with(".d.ts") || lower.ends_with(".d.mts") || lower.ends_with(".d.cts") {
        return Dts;
    }
    if lower.contains(".stories.") || lower.contains(".story.") {
        return Storybook;
    }
    if lower.ends_with(".tar.gz")
        || lower.ends_with(".tar.xz")
        || lower.ends_with(".tar.bz2")
        || lower.ends_with(".tar.zst")
    {
        return Zip;
    }

    // 3. 扩展名匹配。
    let Some((_, ext)) = lower.rsplit_once('.') else {
        return DefaultFile;
    };
    match ext {
        "html" | "htm" | "xhtml" => Html,
        "css" => Css,
        "scss" | "sass" => Scss,
        "less" => Less,
        "js" | "mjs" | "cjs" => Js,
        "ts" | "mts" | "cts" | "ets" => Ts,
        "jsx" => ReactJs,
        "tsx" => ReactTs,
        "vue" => Vue,
        "svelte" => Svelte,
        "astro" => Astro,
        "graphql" | "gql" => Graphql,
        "wasm" | "wat" => Wasm,
        "rs" => {
            if dark {
                RustLight
            } else {
                Rust
            }
        }
        "go" => Go,
        "py" | "pyi" | "pyw" => Python,
        "java" => Java,
        "kt" | "kts" => Kotlin,
        "c" => C,
        "h" => CHeader,
        "cpp" | "cc" | "cxx" | "c++" => Cpp,
        "hpp" | "hh" | "hxx" | "h++" => CppHeader,
        "cs" => Csharp,
        "swift" => Swift,
        "dart" => Dart,
        "rb" | "gemspec" | "rake" => Ruby,
        "php" => Php,
        "lua" => Lua,
        "zig" | "zon" => Zig,
        "scala" | "sc" => Scala,
        "ex" | "exs" => Elixir,
        "hs" | "lhs" => Haskell,
        "r" => R,
        "jl" => Julia,
        "pl" | "pm" => Perl,
        "groovy" | "gradle" => Groovy,
        "sh" | "bash" | "zsh" | "fish" | "ksh" => Shell,
        "ps1" | "psm1" | "psd1" => Powershell,
        "bat" | "cmd" => Bat,
        "sql" | "ddl" | "dml" => Sql,
        "sqlite" | "sqlite3" => Sqlite,
        "db" => Db,
        "proto" => Protobuf,
        "tf" | "tfvars" | "hcl" => Terraform,
        "tex" | "sty" | "cls" | "bib" => Tex,
        "prisma" => Prisma,
        "cmake" => Cmake,
        "json" | "jsonc" | "jsonl" | "ndjson" => Json,
        "json5" => Json5,
        "yaml" | "yml" => Yaml,
        "toml" => Toml,
        "xml" | "plist" | "xaml" | "xsl" | "xsd" | "csproj" | "wxs" => Xml,
        "ini" | "cfg" | "conf" | "properties" => Ini,
        "md" | "markdown" | "mkd" | "qmd" => Markdown,
        "mdx" => Mdx,
        "txt" | "rst" | "adoc" => Text,
        "log" => Log,
        "pdf" => Pdf,
        "doc" | "docx" | "rtf" => Word,
        "xls" | "xlsx" | "ods" => Excel,
        "csv" | "tsv" => Csv,
        "svg" => Svg,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "avif" | "heic" | "tiff" => Image,
        "mp3" | "wav" | "flac" | "ogg" | "aac" | "m4a" | "opus" => Audio,
        "mp4" | "mov" | "mkv" | "webm" | "avi" | "m4v" => Video,
        "ttf" | "otf" | "woff" | "woff2" | "eot" => Font,
        "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" | "dmg" | "deb" | "rpm" => Zip,
        "key" | "pem" | "pub" => Key,
        "crt" | "cer" | "pfx" | "p12" => Cert,
        "diff" | "patch" => Diff,
        "po" | "pot" | "mo" | "ftl" => Poedit,
        "exe" | "dll" | "so" | "dylib" | "o" | "a" | "bin" | "class" => Binary,
        "lock" | "rc" | "nsi" | "nsh" => Config,
        _ => DefaultFile,
    }
}

/// 按目录名与展开状态匹配对应的 `vscode-icons` 语义文件夹图标。
pub fn match_folder_icon(name: &str, open: bool) -> VsIcon {
    use VsIcon::*;
    let lowered = lower_cow(name);
    let pair = match lowered.as_ref() {
        "src" | "source" | "sources" => (FolderSrc, FolderSrcOpened),
        "component" | "components" | "widgets" => (FolderComponent, FolderComponentOpened),
        "asset" | "assets" | "resources" | "res" => (FolderAsset, FolderAssetOpened),
        "image" | "images" | "img" | "imgs" | "icons" | "icon" | "media" => {
            (FolderImages, FolderImagesOpened)
        }
        "locale" | "locales" | "i18n" | "l10n" | "lang" | "langs" | "languages"
        | "translations" => (FolderLocale, FolderLocaleOpened),
        "public" | "static" | "www" => (FolderPublic, FolderPublicOpened),
        "dist" | "build" | "out" | "output" | "target" | "release" => {
            (FolderDist, FolderDistOpened)
        }
        "node_modules" => (FolderNode, FolderNodeOpened),
        "test" | "tests" | "__tests__" | "spec" | "specs" | "e2e" => (FolderTest, FolderTestOpened),
        ".git" => (FolderGit, FolderGitOpened),
        ".github" => (FolderGithub, FolderGithubOpened),
        ".vscode" => (FolderVscode, FolderVscodeOpened),
        "doc" | "docs" | "documentation" => (FolderDocs, FolderDocsOpened),
        "config" | "configs" | ".config" | "settings" => (FolderConfig, FolderConfigOpened),
        "view" | "views" | "page" | "pages" | "screen" | "screens" | "layout" | "layouts" => {
            (FolderView, FolderViewOpened)
        }
        "api" | "apis" | "service" | "services" => (FolderApi, FolderApiOpened),
        "hook" | "hooks" | "composable" | "composables" => (FolderHook, FolderHookOpened),
        "style" | "styles" | "css" | "scss" | "sass" | "less" => (FolderStyle, FolderStyleOpened),
        "script" | "scripts" => (FolderScript, FolderScriptOpened),
        "tool" | "tools" | "xtask" => (FolderTools, FolderToolsOpened),
        "package" | "packages" | "crates" | "pkg" | "modules" => {
            (FolderPackage, FolderPackageOpened)
        }
        "plugin" | "plugins" | "extension" | "extensions" => (FolderPlugin, FolderPluginOpened),
        "route" | "routes" | "router" => (FolderRoute, FolderRouteOpened),
        "theme" | "themes" => (FolderTheme, FolderThemeOpened),
        "type" | "types" | "typings" | "@types" => (FolderTypings, FolderTypingsOpened),
        "util" | "utils" | "helper" | "helpers" | "lib" | "shared" | "common" => {
            (FolderHelper, FolderHelperOpened)
        }
        "model" | "models" | "schema" | "schemas" | "entity" | "entities" => {
            (FolderModel, FolderModelOpened)
        }
        "docker" | ".docker" => (FolderDocker, FolderDockerOpened),
        "db" | "database" | "databases" | "migrations" | "sql" => (FolderDb, FolderDbOpened),
        "font" | "fonts" => (FolderFonts, FolderFontsOpened),
        "server" | "backend" => (FolderServer, FolderServerOpened),
        "client" | "frontend" | "web" => (FolderClient, FolderClientOpened),
        "app" | "apps" => (FolderApp, FolderAppOpened),
        _ => (DefaultFolder, DefaultFolderOpened),
    };
    if open { pair.1 } else { pair.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_packed_vscode_icon_decompresses_and_renders() {
        for idx in 0..VsIcon::COUNT {
            let svg = decompress_svg(idx).unwrap_or_else(|| panic!("missing icon #{idx}"));
            let pic = winc_preview::svg::load(&svg, None, None)
                .unwrap_or_else(|e| panic!("failed to parse icon #{idx}: {e}"));
            let pixels = pic.render(16, 16);
            assert_eq!(pixels.width, 16);
            assert_eq!(pixels.height, 16);
            assert_eq!(pixels.rgba.len(), 16 * 16 * 4);
        }
    }

    #[test]
    fn file_and_folder_matchers_cover_common_frontend_and_rust_entries() {
        assert_eq!(match_file_icon("App.vue", true), VsIcon::Vue);
        assert_eq!(match_file_icon("index.tsx", true), VsIcon::ReactTs);
        assert_eq!(match_file_icon("vite.config.ts", true), VsIcon::Vite);
        assert_eq!(
            match_file_icon("tailwind.config.js", true),
            VsIcon::Tailwind
        );
        assert_eq!(match_file_icon("Cargo.toml", true), VsIcon::Cargo);
        assert_eq!(match_file_icon("main.rs", true), VsIcon::RustLight);
        assert_eq!(match_file_icon("main.rs", false), VsIcon::Rust);
        assert_eq!(match_folder_icon("locales", false), VsIcon::FolderLocale);
        assert_eq!(
            match_folder_icon("locales", true),
            VsIcon::FolderLocaleOpened
        );
        assert_eq!(match_folder_icon("crates", false), VsIcon::FolderPackage);
        assert_eq!(
            match_folder_icon("unknown_dir", false),
            VsIcon::DefaultFolder
        );
    }
}
