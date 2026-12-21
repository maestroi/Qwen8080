//! Source-line lexer for Z80 source: comments, labels, mnemonics and
//! top-level comma-separated operands. Standard Zilog mnemonics are
//! case-insensitive; single-quoted strings and character literals keep
//! their contents verbatim.

/// Directives this assembler understands.
pub const DIRECTIVES: [&str; 6] = ["ORG", "EQU", "DB", "DW", "DS", "END"];

/// One parsed source line: 1-based number, optional label, mnemonic and
/// trimmed operand strings.
#[derive(Debug, Clone)]
pub struct Line {
    pub num: usize,
    /// 1-based column of the mnemonic (or of the label when there is no
    /// mnemonic).
    pub column: usize,
    pub label: Option<String>,
    /// Mnemonic or directive, uppercased. Empty for a label-only line.
    pub mn: String,
    pub ops: Vec<String>,
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Strip a `;` comment, ignoring semicolons inside quoted strings. A
/// trailing apostrophe on a register name (`AF'`) is not a string opener.
fn strip_comment(line: &str) -> &str {
    let chars: Vec<char> = line.chars().collect();
    let mut in_string = false;
    for (i, &c) in chars.iter().enumerate() {
        if c == ';' && !in_string {
            let byte = line
                .char_indices()
                .nth(i)
                .map(|(b, _)| b)
                .unwrap_or(line.len());
            return &line[..byte];
        }
        if c == '\'' {
            if in_string {
                in_string = false;
            } else if i == 0 || !is_ident_char(chars[i - 1]) {
                in_string = true;
            }
        }
    }
    line
}

/// Split an operand list on commas outside quotes and parentheses.
pub fn split_ops(s: &str) -> Vec<String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren = 0usize;
    let mut in_string = false;
    for (i, &c) in chars.iter().enumerate() {
        match c {
            '\'' => {
                if in_string {
                    in_string = false;
                } else if i == 0 || !is_ident_char(chars[i - 1]) {
                    in_string = true;
                }
                cur.push(c);
            }
            '(' if !in_string => {
                paren += 1;
                cur.push(c);
            }
            ')' if !in_string => {
                paren = paren.saturating_sub(1);
                cur.push(c);
            }
            ',' if paren == 0 && !in_string => {
                out.push(std::mem::take(&mut cur));
            }
            _ => cur.push(c),
        }
    }
    if !cur.trim().is_empty() || !out.is_empty() {
        out.push(cur);
    }
    out.into_iter()
        .map(|o| o.trim().to_string())
        .filter(|o| !o.is_empty())
        .collect()
}

pub fn is_directive(word: &str) -> bool {
    DIRECTIVES.contains(&word.to_ascii_uppercase().as_str())
}

pub fn is_mnemonic(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && crate::opcode::is_mnemonic(&word.to_ascii_uppercase())
}

fn label_name(s: &str) -> String {
    s.trim().trim_end_matches(':').to_ascii_uppercase()
}

fn split_first(s: &str) -> (&str, &str) {
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    (&s[..end], s[end..].trim_start())
}

/// Parse one source line into a statement, or None for blank/comment-only.
pub fn parse_line(num: usize, raw: &str) -> Result<Option<Line>, String> {
    let no_comment = strip_comment(raw);
    let stripped = no_comment.trim();
    if stripped.is_empty() {
        return Ok(None);
    }
    let base = raw.len() - raw.trim_start().len();
    let (first, rest) = split_first(stripped);

    let mut label: Option<String> = None;
    let (mn, ops_src, col_token): (&str, &str, &str);

    if let Some(lbl) = first.strip_suffix(':') {
        if lbl.is_empty() {
            return Err("empty label".into());
        }
        label = Some(label_name(lbl));
        let (next_mn, next_rest) = split_first(rest);
        mn = next_mn;
        ops_src = next_rest;
        col_token = if next_mn.is_empty() { first } else { next_mn };
        if !next_mn.is_empty() && !is_directive(next_mn) && !is_mnemonic(next_mn) {
            return Err(format!(
                "unknown mnemonic '{}'",
                next_mn.to_ascii_uppercase()
            ));
        }
    } else if is_directive(first) || is_mnemonic(first) {
        mn = first;
        ops_src = rest;
        col_token = first;
    } else if rest.is_empty() {
        label = Some(label_name(first));
        mn = "";
        ops_src = "";
        col_token = first;
    } else {
        let (second, rest2) = split_first(rest);
        if is_directive(second) || is_mnemonic(second) {
            label = Some(label_name(first));
            mn = second;
            ops_src = rest2;
            col_token = second;
        } else {
            return Err(format!(
                "expected a mnemonic or directive after '{}'",
                first
            ));
        }
    }

    let mn_up = mn.to_ascii_uppercase();
    let column = if mn_up.is_empty() {
        1 + raw.len() - raw.trim_start().len()
            + stripped[..stripped.find(first).unwrap_or(0)]
                .chars()
                .count()
    } else {
        // Find the mnemonic token in `stripped`, measured in characters.
        let byte = stripped
            .find(mn)
            .or_else(|| stripped.find(col_token))
            .unwrap_or(0);
        1 + raw[..base].chars().count() + stripped[..byte].chars().count()
    };
    let ops = if mn_up.is_empty() {
        Vec::new()
    } else {
        split_ops(ops_src)
    };
    Ok(Some(Line {
        num,
        column,
        label,
        mn: mn_up,
        ops,
    }))
}

/// Parse all non-empty statements in a source line.
pub fn parse_statements(num: usize, raw: &str) -> Result<Vec<Line>, String> {
    let stripped = strip_comment(raw).trim();
    if stripped.is_empty() {
        return Ok(Vec::new());
    }
    Ok(parse_line(num, raw)?.into_iter().collect())
}
