//! 解析 JSON/JSONC、YAML 以及 JS/TS 对象导出格式的多语言文件，展平为点路径键值表。

use std::collections::HashMap;

/// 按文件扩展名解析多语言文件内容为扁平键值表。
pub fn parse_file(ext: &str, text: &str) -> HashMap<String, String> {
    match ext {
        "json" | "jsonc" | "json5" => parse_js_or_json(text),
        "yaml" | "yml" => parse_yaml(text),
        "js" | "mjs" | "cjs" | "ts" | "mts" | "cts" => parse_js_export(text),
        _ => HashMap::new(),
    }
}

/// 解析 JSON / JSONC / JS 对象字面量，支持注释、尾随逗号、单双引号与反引号静态字符串。
pub fn parse_js_or_json(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut parser = ObjParser::new(text);
    parser.skip_ws_and_comments();
    if parser.peek() == Some(b'{') {
        let mut prefix = String::new();
        parser.parse_object(&mut prefix, &mut out);
    }
    out
}

/// 从 JS/TS 模块源码中提取导出的根对象字面量（支持 `export default`、`module.exports =`、
/// `export const xxx =`、`const xxx = { ... }; export default xxx;` 以及 `defineLocale({ ... })`）。
pub fn parse_js_export(text: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let mut locals: HashMap<String, HashMap<String, String>> = HashMap::new();
    let mut parser = ObjParser::new(text);
    while !parser.eof() {
        parser.skip_ws_and_comments();
        if parser.eat_keyword("export") {
            parser.skip_ws_and_comments();
            if parser.eat_keyword("default") {
                parser.skip_ws_and_comments();
                let saved = parser.pos;
                if let Some(ident) = parser.read_ident() {
                    parser.skip_ws_and_comments();
                    if parser.peek() != Some(b'(')
                        && let Some(bound) = locals.remove(&ident)
                    {
                        return bound;
                    }
                }
                parser.pos = saved;
                parser.skip_to_object_start();
                if parser.peek() == Some(b'{') {
                    let mut prefix = String::new();
                    parser.parse_object(&mut prefix, &mut out);
                    if !out.is_empty() {
                        return out;
                    }
                }
                continue;
            }
            if parser.eat_keyword("const") || parser.eat_keyword("let") || parser.eat_keyword("var")
            {
                parser.skip_ws_and_comments();
                let name = parser.read_ident();
                parser.skip_until_byte(b'=');
                if parser.peek() == Some(b'=') {
                    parser.pos += 1;
                    parser.skip_to_object_start();
                    if parser.peek() == Some(b'{') {
                        let mut parsed = HashMap::new();
                        let mut prefix = String::new();
                        parser.parse_object(&mut prefix, &mut parsed);
                        if let Some(name) = name {
                            locals.insert(name, parsed.clone());
                        }
                        out.extend(parsed);
                    }
                }
                continue;
            }
        }
        if parser.eat_keyword("const") || parser.eat_keyword("let") || parser.eat_keyword("var") {
            parser.skip_ws_and_comments();
            if let Some(name) = parser.read_ident() {
                parser.skip_until_byte(b'=');
                if parser.peek() == Some(b'=') {
                    parser.pos += 1;
                    parser.skip_to_object_start();
                    if parser.peek() == Some(b'{') {
                        let mut parsed = HashMap::new();
                        let mut prefix = String::new();
                        parser.parse_object(&mut prefix, &mut parsed);
                        if !parsed.is_empty() {
                            locals.insert(name, parsed);
                        }
                    }
                }
            }
            continue;
        }
        if parser.starts_with("module.exports") || parser.starts_with("exports.default") {
            parser.skip_until_byte(b'=');
            if parser.peek() == Some(b'=') {
                parser.pos += 1;
                parser.skip_ws_and_comments();
                let saved = parser.pos;
                if let Some(ident) = parser.read_ident() {
                    parser.skip_ws_and_comments();
                    if parser.peek() != Some(b'(')
                        && let Some(bound) = locals.remove(&ident)
                    {
                        return bound;
                    }
                }
                parser.pos = saved;
                parser.skip_to_object_start();
                if parser.peek() == Some(b'{') {
                    let mut prefix = String::new();
                    parser.parse_object(&mut prefix, &mut out);
                    if !out.is_empty() {
                        return out;
                    }
                }
            }
            continue;
        }
        parser.advance_token();
    }
    // 兜底：处理顶层直接写对象或未识别包装的情况。
    if out.is_empty() {
        let mut fallback = ObjParser::new(text);
        fallback.skip_ws_and_comments();
        if fallback.peek() == Some(b'{') {
            let mut prefix = String::new();
            fallback.parse_object(&mut prefix, &mut out);
        }
    }
    out
}

/// 轻量级 YAML 键值对与嵌套映射解析器。
pub fn parse_yaml(text: &str) -> HashMap<String, String> {
    let text = text.strip_prefix('\u{FEFF}').unwrap_or(text);
    let mut out = HashMap::new();
    let mut stack: Vec<(usize, String)> = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0;

    while i < lines.len() {
        let raw = lines[i];
        i += 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed == "---" || trimmed == "..." {
            continue;
        }
        let indent = raw.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
        let content = &raw[indent..];
        if content.starts_with("- ") {
            continue;
        }
        let Some((key_raw, val_raw)) = split_yaml_key_val(content) else {
            continue;
        };
        let key = unquote_yaml(key_raw.trim());
        if key.is_empty() {
            continue;
        }
        while stack.last().is_some_and(|(ind, _)| *ind >= indent) {
            stack.pop();
        }
        let val_trimmed = strip_yaml_comment(val_raw).trim();
        if val_trimmed.is_empty() {
            stack.push((indent, key));
        } else if matches!(val_trimmed, "|" | ">" | "|-" | ">-" | "|+" | ">+") {
            let folded = val_trimmed.starts_with('>');
            let mut block = String::new();
            let mut block_indent: Option<usize> = None;
            while i < lines.len() {
                let next = lines[i];
                if next.trim().is_empty() {
                    block.push('\n');
                    i += 1;
                    continue;
                }
                let next_indent = next
                    .bytes()
                    .take_while(|&b| b == b' ' || b == b'\t')
                    .count();
                if next_indent <= indent {
                    break;
                }
                let base = *block_indent.get_or_insert(next_indent);
                let slice = if next_indent >= base {
                    &next[base..]
                } else {
                    next.trim_start()
                };
                if !block.is_empty() && !block.ends_with('\n') {
                    block.push(if folded { ' ' } else { '\n' });
                }
                block.push_str(slice);
                i += 1;
            }
            let full_key = join_yaml_key(&stack, &key);
            out.insert(full_key, block.trim_end_matches('\n').to_owned());
        } else {
            let full_key = join_yaml_key(&stack, &key);
            out.insert(full_key, unquote_yaml(val_trimmed));
        }
    }

    out
}

fn join_yaml_key(stack: &[(usize, String)], leaf: &str) -> String {
    let mut full = String::new();
    for (_, seg) in stack {
        if !full.is_empty() {
            full.push('.');
        }
        full.push_str(seg);
    }
    if !full.is_empty() {
        full.push('.');
    }
    full.push_str(leaf);
    full
}

fn split_yaml_key_val(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' && q == b'"' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
            continue;
        }
        if b == b':' {
            let next = bytes.get(idx + 1).copied();
            if next.is_none() || matches!(next, Some(b' ' | b'\t' | b'\r')) {
                return Some((&line[..idx], line[idx + 1..].trim_start()));
            }
        }
    }
    None
}

fn strip_yaml_comment(val: &str) -> &str {
    let bytes = val.as_bytes();
    let mut quote: Option<u8> = None;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if let Some(q) = quote {
            if escaped {
                escaped = false;
            } else if b == b'\\' && q == b'"' {
                escaped = true;
            } else if b == q {
                quote = None;
            }
            continue;
        }
        if b == b'\'' || b == b'"' {
            quote = Some(b);
        } else if b == b'#' && (idx == 0 || bytes[idx - 1].is_ascii_whitespace()) {
            return &val[..idx];
        }
    }
    val
}

fn unquote_yaml(s: &str) -> String {
    if s.len() >= 2 && s.starts_with('"') && s.ends_with('"') {
        unescape_string(&s[1..s.len() - 1])
    } else if s.len() >= 2 && s.starts_with('\'') && s.ends_with('\'') {
        s[1..s.len() - 1].replace("''", "'")
    } else {
        s.to_owned()
    }
}

/// 递归下降对象字面量解析器，同时兼容标准 JSON、JSONC、JSON5 与常见 JS/TS 对象。
struct ObjParser<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ObjParser<'a> {
    fn new(src: &'a str) -> Self {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
        }
    }

    fn eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn starts_with(&self, s: &str) -> bool {
        self.bytes
            .get(self.pos..)
            .is_some_and(|rest| rest.starts_with(s.as_bytes()))
    }

    /// 前进一个完整 UTF-8 字符，保证 `self.pos` 始终停留在字符边界上。
    fn advance_char(&mut self) {
        if self.pos >= self.bytes.len() {
            return;
        }
        self.pos += 1;
        while self.pos < self.bytes.len() && (self.bytes[self.pos] & 0b1100_0000) == 0b1000_0000 {
            self.pos += 1;
        }
    }

    fn skip_ws_and_comments(&mut self) {
        while !self.eof() {
            let b = self.bytes[self.pos];
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else if self.starts_with("//") {
                self.pos += 2;
                while !self.eof() && self.bytes[self.pos] != b'\n' {
                    self.advance_char();
                }
            } else if self.starts_with("/*") {
                self.pos += 2;
                while self.pos + 1 < self.bytes.len()
                    && !(self.bytes[self.pos] == b'*' && self.bytes[self.pos + 1] == b'/')
                {
                    self.advance_char();
                }
                if self.pos + 1 < self.bytes.len() {
                    self.pos += 2;
                } else {
                    self.pos = self.bytes.len();
                }
            } else {
                break;
            }
        }
    }

    fn eat_keyword(&mut self, kw: &str) -> bool {
        if !self.starts_with(kw) {
            return false;
        }
        let end = self.pos + kw.len();
        if self
            .bytes
            .get(end)
            .is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
        {
            return false;
        }
        self.pos = end;
        true
    }

    fn read_ident(&mut self) -> Option<String> {
        let start = self.pos;
        let first = self.peek()?;
        if !(first.is_ascii_alphabetic() || first == b'_' || first == b'$') {
            return None;
        }
        self.pos += 1;
        while self
            .peek()
            .is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'$')
        {
            self.pos += 1;
        }
        self.src.get(start..self.pos).map(str::to_owned)
    }

    fn skip_until_byte(&mut self, target: u8) {
        while !self.eof() {
            self.skip_ws_and_comments();
            if self.peek() == Some(target) {
                return;
            }
            if matches!(self.peek(), Some(b'\'' | b'"' | b'`')) {
                let _ = self.parse_string();
            } else {
                self.advance_char();
            }
        }
    }

    /// 跳过对象前的包装调用（如 `defineMessages({ ... })`、`({ ... })`）与类型注解。
    fn skip_to_object_start(&mut self) {
        for _ in 0..8 {
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b'{') => return,
                Some(b'(') => {
                    self.pos += 1;
                }
                Some(b) if b.is_ascii_alphabetic() || b == b'_' || b == b'$' => {
                    while self.peek().is_some_and(|c| {
                        c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c == b'.'
                    }) {
                        self.pos += 1;
                    }
                    self.skip_ws_and_comments();
                    if self.peek() == Some(b'<') {
                        self.skip_balanced(b'<', b'>');
                    }
                }
                _ => return,
            }
        }
    }

    fn advance_token(&mut self) {
        self.skip_ws_and_comments();
        let Some(b) = self.peek() else {
            return;
        };
        match b {
            b'\'' | b'"' | b'`' => {
                let _ = self.parse_string();
            }
            b if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' => {
                while self
                    .peek()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'$')
                {
                    self.pos += 1;
                }
            }
            _ => self.advance_char(),
        }
    }

    fn parse_object(&mut self, prefix: &mut String, out: &mut HashMap<String, String>) {
        if self.peek() != Some(b'{') {
            return;
        }
        self.pos += 1;
        loop {
            self.skip_ws_and_comments();
            match self.peek() {
                None | Some(b'}') => {
                    if self.peek() == Some(b'}') {
                        self.pos += 1;
                    }
                    return;
                }
                Some(b',') => {
                    self.pos += 1;
                    continue;
                }
                _ => {}
            }
            // 跳过展开语法 `...other`
            if self.starts_with("...") {
                self.pos += 3;
                self.skip_value();
                continue;
            }
            let Some(key) = self.parse_key() else {
                self.skip_to_comma_or_brace();
                continue;
            };
            self.skip_ws_and_comments();
            if self.peek() != Some(b':') {
                self.skip_to_comma_or_brace();
                continue;
            }
            self.pos += 1;
            self.skip_ws_and_comments();

            let prev_len = prefix.len();
            if !prefix.is_empty() {
                prefix.push('.');
            }
            prefix.push_str(&key);

            match self.peek() {
                Some(b'{') => self.parse_object(prefix, out),
                Some(b'\'' | b'"' | b'`') => {
                    if let Some(val) = self.parse_string() {
                        out.insert(prefix.clone(), val);
                    }
                    self.skip_to_comma_or_brace();
                }
                _ => {
                    self.skip_value();
                }
            }
            prefix.truncate(prev_len);
        }
    }

    fn parse_key(&mut self) -> Option<String> {
        self.skip_ws_and_comments();
        match self.peek()? {
            b'\'' | b'"' | b'`' => self.parse_string(),
            b if b.is_ascii_alphanumeric() || b == b'_' || b == b'$' => {
                let start = self.pos;
                while self.peek().is_some_and(|c| {
                    c.is_ascii_alphanumeric() || c == b'_' || c == b'$' || c == b'-'
                }) {
                    self.pos += 1;
                }
                self.src.get(start..self.pos).map(str::to_owned)
            }
            _ => None,
        }
    }

    fn parse_string(&mut self) -> Option<String> {
        let quote = self.peek()?;
        if !matches!(quote, b'\'' | b'"' | b'`') {
            return None;
        }
        self.pos += 1;
        let start = self.pos;
        let mut has_escape = false;
        while !self.eof() {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                has_escape = true;
                self.pos += 1;
                self.advance_char();
                continue;
            }
            if b == quote {
                let raw = self.src.get(start..self.pos)?;
                self.pos += 1;
                return Some(if has_escape {
                    unescape_string(raw)
                } else {
                    raw.to_owned()
                });
            }
            self.advance_char();
        }
        None
    }

    fn skip_value(&mut self) {
        self.skip_ws_and_comments();
        match self.peek() {
            Some(b'{') => self.skip_balanced(b'{', b'}'),
            Some(b'[') => self.skip_balanced(b'[', b']'),
            Some(b'(') => self.skip_balanced(b'(', b')'),
            Some(b'\'' | b'"' | b'`') => {
                let _ = self.parse_string();
            }
            _ => self.skip_to_comma_or_brace(),
        }
    }

    fn skip_balanced(&mut self, open: u8, close: u8) {
        if self.peek() != Some(open) {
            return;
        }
        let mut depth = 0usize;
        while !self.eof() {
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b'\'' | b'"' | b'`') => {
                    let _ = self.parse_string();
                }
                Some(b) if b == open => {
                    depth += 1;
                    self.pos += 1;
                }
                Some(b) if b == close => {
                    depth = depth.saturating_sub(1);
                    self.pos += 1;
                    if depth == 0 {
                        return;
                    }
                }
                Some(_) => self.advance_char(),
                None => return,
            }
        }
    }

    fn skip_to_comma_or_brace(&mut self) {
        let mut paren = 0usize;
        let mut bracket = 0usize;
        while !self.eof() {
            self.skip_ws_and_comments();
            match self.peek() {
                Some(b'\'' | b'"' | b'`') => {
                    let _ = self.parse_string();
                }
                Some(b'(') => {
                    paren += 1;
                    self.pos += 1;
                }
                Some(b')') => {
                    paren = paren.saturating_sub(1);
                    self.pos += 1;
                }
                Some(b'[') => {
                    bracket += 1;
                    self.pos += 1;
                }
                Some(b']') => {
                    bracket = bracket.saturating_sub(1);
                    self.pos += 1;
                }
                Some(b'{') => self.skip_balanced(b'{', b'}'),
                Some(b',') if paren == 0 && bracket == 0 => {
                    self.pos += 1;
                    return;
                }
                Some(b'}') if paren == 0 && bracket == 0 => return,
                Some(_) => self.advance_char(),
                None => return,
            }
        }
    }
}

/// 反转义 JSON/JS 字符串中的转义序列。
pub(crate) fn unescape_string(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('\\') => out.push('\\'),
            Some('\'') => out.push('\''),
            Some('"') => out.push('"'),
            Some('`') => out.push('`'),
            Some('/') => out.push('/'),
            Some('u') => {
                if let Some(code) = read_hex4(&mut chars) {
                    if (0xD800..=0xDBFF).contains(&code)
                        && chars.peek() == Some(&'\\')
                        && let Some(low) = read_surrogate_low(&mut chars)
                    {
                        let combined = 0x10000
                            + (((u32::from(code) - 0xD800) << 10) | (u32::from(low) - 0xDC00));
                        if let Some(ch) = char::from_u32(combined) {
                            out.push(ch);
                            continue;
                        }
                    }
                    if let Some(ch) = char::from_u32(u32::from(code)) {
                        out.push(ch);
                    }
                }
            }
            Some(other) => out.push(other),
            None => break,
        }
    }
    out
}

fn read_hex4(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<u16> {
    let mut val = 0u16;
    for _ in 0..4 {
        let digit = chars.next()?.to_digit(16)? as u16;
        val = (val << 4) | digit;
    }
    Some(val)
}

fn read_surrogate_low(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> Option<u16> {
    let mut clone = chars.clone();
    if clone.next() != Some('\\') || clone.next() != Some('u') {
        return None;
    }
    let low = read_hex4(&mut clone)?;
    if (0xDC00..=0xDFFF).contains(&low) {
        *chars = clone;
        Some(low)
    } else {
        None
    }
}
