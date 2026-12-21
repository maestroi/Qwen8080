//! Source-line lexer: comment stripping, `!` statement splitting and the
//! label / mnemonic / operand split. The syntax is Digital Research's
//! (M2): labels with or without a colon (`CPU:` and `WELCOM DB ...`), a
//! label alone on a line followed only by a comment, `;` comments, `!`
//! statement separators (`PUSH H! PUSH D! PUSH B`), Intel mnemonics and
//! the directives ORG / EQU / SET / DB / DW / DS / END / IF / ELSE / ENDIF /
//! TITLE. Everything except DB/DW string text is case-insensitive.

/// The directives this assembler understands.
pub const DIRECTIVES: [&str; 11] = [
    "ORG", "EQU", "SET", "DB", "DW", "DS", "END", "IF", "ELSE", "ENDIF", "TITLE",
];

/// One parsed source line: 1-based number, optional label, mnemonic and
/// trimmed operand strings.
#[derive(Debug, Clone)]
pub struct Line {
    /// 1-based line number in the source.
    pub num: usize,
    /// 1-based column of the mnemonic (or label-only token).
    pub column: usize,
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

/// Parse every statement on one source line: strip the `;` comment,
/// split on `!` statement separators (outside strings and parentheses),
/// then parse each segment. A `!` inside a comment or a DB string is
/// text, not a separator.
pub fn parse_statements(num: usize, raw: &str) -> Result<Vec<Line>, String> {
    let stripped = strip_comment(raw);
    let mut out = Vec::new();
    for (offset, segment) in split_bang(stripped) {
        let leading = segment.len() - segment.trim_start().len();
        let base_col = offset + leading + 1;
        if let Some(line) = parse_stmt(num, segment.trim(), base_col)? {
            out.push(line);
        }
    }
    Ok(out)
}

/// Split `s` on `!` characters outside single quotes and parentheses.
fn split_bang(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut paren = 0usize;
    let mut in_string = false;
    for (i, c) in s.char_indices() {
        match c {
            '\'' => in_string = !in_string,
            '(' if !in_string => paren += 1,
            ')' if !in_string => paren = paren.saturating_sub(1),
            '!' if !in_string && paren == 0 => {
                out.push((start, &s[start..i]));
                start = i + 1;
            }
            _ => {}
        }
    }
    out.push((start, &s[start..]));
    out
}

/// Insert a space after a colon that glues a label to the next token in
/// the segment's first whitespace-delimited token (`comaddr:dw` ->
/// `comaddr: dw`). A trailing colon (`CPU:`) or a colon inside an
/// operand (`DB 'A:B'` — the first token is then the mnemonic) is left
/// alone.
fn unglue_label(stripped: &str) -> String {
    let end = stripped
        .find(|c: char| c.is_whitespace())
        .unwrap_or(stripped.len());
    let (first, rest) = stripped.split_at(end);
    match first.find(':') {
        Some(i) if i > 0 && i + 1 < first.len() => {
            format!("{}: {}{}", &first[..i], &first[i + 1..], rest)
        }
        _ => stripped.to_string(),
    }
}

/// Parse one comment-free, `!`-free statement segment. Returns None for
/// blank segments. A segment that is only a label (with or without a
/// colon) defines the label and emits nothing — DUMP.ASM's `OPENOK:` +
/// comment lines.
/// DRI's scanner strips `$` inside identifiers (TDOLL in AS2SCAN.ASM),
/// so `bdos$inr:` defines `BDOSINR` — the same name the expression side
/// tokenizes to.
fn label_name(s: &str) -> String {
    s.chars()
        .filter(|&c| c != '$')
        .collect::<String>()
        .to_ascii_uppercase()
}

fn parse_stmt(num: usize, stripped: &str, base_col: usize) -> Result<Option<Line>, String> {
    if stripped.is_empty() {
        return Ok(None);
    }
    // DRI source glues a label to its directive with no space (`comaddr:dw`
    // in OS2CCP.ASM, `compcol:db` in OS3BDOS.ASM): split such a colon off
    // the first token so the parser below sees `comaddr:` + `dw`.
    let stripped = unglue_label(stripped);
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
        label = Some(label_name(stripped_label));
        let rest_end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
        let (mn_tok, ops) = rest.split_at(rest_end);
        (mn_tok, ops)
    } else if is_directive(first) || is_mnemonic(first) {
        (first, rest)
    } else if rest.is_empty() {
        // A bare label alone on the line: `STKTOP`.
        label = Some(label_name(first));
        ("", "")
    } else {
        // A label without a colon: `WELCOM DB ...`, `TEMP2 DS 1`,
        // `STACK EQU ...`. The next token must be a directive or a
        // mnemonic; anything else is an error.
        let rest_end = rest.find(|c: char| c.is_whitespace()).unwrap_or(rest.len());
        let (second, rest2) = rest.split_at(rest_end);
        if !is_directive(second) && !is_mnemonic(second) {
            return Err(format!("expected a mnemonic or directive after '{first}'"));
        }
        label = Some(label_name(first));
        (second, rest2)
    };

    if mn.is_empty() {
        // Label-only line: the label is defined, nothing is emitted.
        return Ok(Some(Line {
            num,
            column: base_col,
            label,
            mn: String::new(),
            ops: Vec::new(),
        }));
    }
    let column = stripped
        .find(mn)
        .map(|byte| base_col + stripped[..byte].chars().count())
        .unwrap_or(base_col);
    let ops = split_ops(ops_src);
    Ok(Some(Line {
        num,
        column,
        label,
        mn: mn.to_ascii_uppercase(),
        ops,
    }))
}
