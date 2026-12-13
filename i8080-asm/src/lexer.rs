//! Source-line lexer: comment stripping, label / mnemonic / operand
//! split. The syntax is the one TST8080.ASM uses (GOAL.md): labels with
//! or without a colon (`CPU:` and `WELCOM DB ...`), `;` comments, Intel
//! mnemonics, and the directives ORG / EQU / DB / DW / DS / END.

/// The directives this assembler understands.
pub const DIRECTIVES: [&str; 6] = ["ORG", "EQU", "DB", "DW", "DS", "END"];

/// One parsed source line: 1-based number, optional label, mnemonic and
/// trimmed operand strings.
#[derive(Debug, Clone)]
pub struct Line {
    /// 1-based line number in the source.
    pub num: usize,
    /// Label defined on this line, if any (EQU labels included — the
    /// caller decides what kind of symbol they are).
    pub label: Option<String>,
    /// Mnemonic or directive, uppercased.
    pub mn: String,
    /// Operand strings, trimmed, split on top-level commas.
    pub ops: Vec<String>,
}

/// Strip a `;` comment, ignoring semicolons inside single-quoted
/// strings (TST8080's message text can contain any character except the
/// quote itself).
fn strip_comment(line: &str) -> &str {
    let mut in_string = false;
    for (i, c) in line.char_indices() {
        match c {
            '\'' => in_string = !in_string,
            ';' if !in_string => return &line[..i],
            _ => {}
        }
    }
    line
}

/// Split an operand list on commas that are not inside parentheses or
/// quotes: `MVI H,(TEMP0 / 0FFH)` -> ["H", "(TEMP0 / 0FFH)"],
/// `DB 'A,B',13` -> ["'A,B'", "13"].
pub fn split_ops(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut paren = 0usize;
    let mut in_string = false;
    for c in s.chars() {
        match c {
            '\'' => {
                in_string = !in_string;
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

/// Is `word` one of the directives?
pub fn is_directive(word: &str) -> bool {
    DIRECTIVES.contains(&word.to_ascii_uppercase().as_str())
}

/// Is `word` a known 8080 mnemonic? (Used to tell a bare label from the
/// mnemonic itself on lines like `WELCOM DB ...` vs `MOV A,B`.) The
/// answer comes from `opcode::size` — the single source of truth for
/// what this assembler encodes — so the two can never drift.
pub fn is_mnemonic(word: &str) -> bool {
    !word.is_empty()
        && word.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && crate::opcode::size(&word.to_ascii_uppercase()).is_some()
}

/// Parse one source line. Returns None for blank / comment-only lines.
pub fn parse_line(num: usize, raw: &str) -> Result<Option<Line>, String> {
    let stripped = strip_comment(raw).trim();
    if stripped.is_empty() {
        return Ok(None);
    }
    // Split off the first whitespace-delimited token; operands may
    // contain spaces (e.g. `(TEMP0 / 0FFH)`) but the label/mnemonic
    // never do.
    let end = stripped
        .find(|c: char| c.is_whitespace())
        .unwrap_or(stripped.len());
    let (first, rest) = stripped.split_at(end);
    let rest = rest.trim();

    let mut label: Option<String> = None;
    let (mn, ops_src) = if let Some(stripped_label) = first.strip_suffix(':') {
        // `CPU: LXI SP,STACK` — the mnemonic is the next token.
        label = Some(stripped_label.to_string());
        let rest_end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
        let (mn_tok, ops) = rest.split_at(rest_end);
        (mn_tok, ops)
    } else if is_directive(first) || is_mnemonic(first) {
        (first, rest)
    } else {
        // A label without a colon: `WELCOM DB ...`, `TEMP2 DS 1`,
        // `STACK EQU ...`. The next token must be a directive or a
        // mnemonic; anything else is an error.
        let rest_end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
        let (second, rest2) = rest.split_at(rest_end);
        if !is_directive(second) && !is_mnemonic(second) {
            return Err(format!("expected a mnemonic or directive after '{first}'"));
        }
        label = Some(first.to_string());
        (second, rest2)
    };

    if mn.is_empty() {
        return Err("line has a label but no mnemonic or directive".into());
    }
    let ops = split_ops(ops_src);
    Ok(Some(Line {
        num,
        label,
        mn: mn.to_ascii_uppercase(),
        ops,
    }))
}
