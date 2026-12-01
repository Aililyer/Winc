//! 单行源码中的 i18n 函数调用快速扫描器。
//!
//! 专为编辑器每帧可见行渲染热路径设计：先用 `memchr` 快速跳过不含 `(` 的行，
//! 零正则开销，支持复用调用方提供的缓冲。

use std::ops::Range;

use memchr::memchr;

use crate::parse::unescape_string;

/// 单行中识别出的一处国际化调用（如 `t('home.title')` 中的 `'home.title'`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallMatch {
    /// 参数字符串字面量（包含两端引号）在行内的字节范围。
    pub byte_range: Range<usize>,
    /// 参数字符串字面量（包含两端引号）在行内的字符下标范围。
    pub char_range: Range<usize>,
    /// 反转义后的多语言 key 文本。
    pub key: String,
}

/// 扫描单行文本 `line`，把匹配 `function_names` 的静态字符串调用写入 `out`。
///
/// 识别 `t('key')`、`$t("key")`、`i18n.t('key')`、`this.$t('key')` 等形式；
/// 含 `${...}` 插值的模板字符串会被忽略。
pub fn scan_line(line: &str, function_names: &[String], out: &mut Vec<CallMatch>) {
    out.clear();
    if function_names.is_empty() || line.len() < 4 {
        return;
    }
    let bytes = line.as_bytes();
    let mut search_from = 0;

    while let Some(rel) = memchr(b'(', &bytes[search_from..]) {
        let open_paren = search_from + rel;
        search_from = open_paren + 1;

        if !matches_function_before(line, open_paren, function_names) {
            continue;
        }
        let mut arg_start = open_paren + 1;
        while arg_start < bytes.len() && bytes[arg_start].is_ascii_whitespace() {
            arg_start += 1;
        }
        let Some(&quote) = bytes.get(arg_start) else {
            continue;
        };
        if !matches!(quote, b'\'' | b'"' | b'`') {
            continue;
        }

        let content_start = arg_start + 1;
        let mut pos = content_start;
        let mut has_escape = false;
        let mut interpolated = false;
        let mut closed_at = None;

        while pos < bytes.len() {
            let b = bytes[pos];
            if b == b'\\' {
                has_escape = true;
                pos += 1;
                if pos < bytes.len() {
                    pos += 1;
                    while pos < bytes.len() && (bytes[pos] & 0b1100_0000) == 0b1000_0000 {
                        pos += 1;
                    }
                }
                continue;
            }
            if quote == b'`' && b == b'$' && bytes.get(pos + 1) == Some(&b'{') {
                interpolated = true;
                break;
            }
            if b == quote {
                closed_at = Some(pos);
                break;
            }
            pos += 1;
        }

        let Some(end_quote) = closed_at else {
            continue;
        };
        if interpolated || end_quote == content_start {
            continue;
        }

        // 确认引号后面紧跟 `)` 或 `,`（允许空格），避免误匹配拼接表达式 `t('a' + b)`。
        let mut after = end_quote + 1;
        while after < bytes.len() && bytes[after].is_ascii_whitespace() {
            after += 1;
        }
        if !matches!(bytes.get(after), Some(b')' | b',')) {
            continue;
        }

        let Some(raw_key) = line.get(content_start..end_quote) else {
            continue;
        };
        let key = if has_escape {
            unescape_string(raw_key)
        } else {
            raw_key.to_owned()
        };
        if key.is_empty() {
            continue;
        }

        let lit_end = end_quote + 1;
        let (Some(before_lit), Some(lit_str)) =
            (line.get(..arg_start), line.get(arg_start..lit_end))
        else {
            continue;
        };
        let char_start = before_lit.chars().count();
        let char_len = lit_str.chars().count();
        out.push(CallMatch {
            byte_range: arg_start..lit_end,
            char_range: char_start..char_start + char_len,
            key,
        });
        search_from = lit_end;
    }
}

fn matches_function_before(line: &str, open_paren: usize, function_names: &[String]) -> bool {
    let bytes = line.as_bytes();
    let mut end = open_paren;
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    if end == 0 {
        return false;
    }
    // 向前回溯包含成员访问 `.` 的标识符链，例如 `this.$t`、`i18n.t`。
    let mut start = end;
    while start > 0 && is_callee_byte(bytes[start - 1]) {
        start -= 1;
    }
    let callee = &line[start..end];
    if callee.is_empty() {
        return false;
    }
    // 过滤函数声明 `function t(...)` 或 `def t(...)`。
    let before = line[..start].trim_end();
    if before.ends_with("function")
        && before
            .len()
            .checked_sub(9)
            .and_then(|i| before.as_bytes().get(i))
            .is_none_or(|b| !is_ident_byte(*b))
    {
        return false;
    }

    function_names.iter().any(|name| {
        if callee == name {
            return true;
        }
        // 支持 `this.$t`、`props.t`、`ctx.i18n.t` 匹配 `$t` / `t` / `i18n.t`。
        callee
            .strip_suffix(name.as_str())
            .is_some_and(|prefix| prefix.ends_with('.'))
    })
}

fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'$'
}

fn is_callee_byte(b: u8) -> bool {
    is_ident_byte(b) || b == b'.'
}
