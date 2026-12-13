//! Expression tokenizer, parser and evaluator for 8080 source.
//!
//! Operands (and ORG/EQU/DS counts) are expressions over labels, EQU
//! symbols, `$` (the location counter) and literals. Literals follow
//! the Intel convention TST8080.ASM uses: a trailing `H` is hex, `O`/`Q`
//! octal, `B` binary, otherwise decimal (e.g. `00100H`, `0FFH`, `256`,
//! `13`); `'A'` is the character's code (DUMP.ASM's `ADI 'A' - 10`).
//! Operators, lowest precedence first: `OR`, `XOR`, `AND`, unary `NOT`,
//! `+ -`, `* / MOD SHL SHR`, unary `-`, parentheses — the DR set
//! (AS5OPER.ASM's OPTAB) keeps AND/OR/XOR/MOD and adds NOT/SHL/SHR;
//! NOT/SHL/SHR evaluate 16-bit like DRI's EXP16, and shift counts
//! above 16 are an error (SHFT). `$` is the value passed in as the
//! location counter — and part of a symbol name when DRI source writes
//! one (`bdos$inr` in OS2CCP.ASM). Every value here is checked against the
//! reference in `tests/m7_tst8080.rs` and `tests/cpm02.rs`.

/// One token of an expression.
#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(i32),
    Ident(String),
    Op(char),
    Word(String),
    Dollar,
}

/// The single-character reserved symbols of the DRI assembler (TV1 in
/// AS4SEAR.ASM of cpm2-plm.zip): the register encodings, which is how
/// OS3BDOS.ASM writes `arech equ b`. Reserved names win over user
/// symbols — BGET runs before LOOKUP in the DRI operand scan.
pub fn reserved(name: &str) -> Option<i32> {
    Some(match name {
        "A" => 7,
        "B" => 0,
        "C" => 1,
        "D" => 2,
        "E" => 3,
        "H" => 4,
        "L" => 5,
        "M" => 6,
        _ => return None,
    })
}

/// Split an expression string into tokens. `lookup` resolves symbol
/// names (it is consulted before number parsing — see the word branch).
fn tokenize(s: &str, lookup: &dyn Fn(&str) -> Option<i32>) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '$' {
            // DRI's scanner strips `$` inside identifiers and numbers
            // (TDOLL in AS2SCAN.ASM: `bdos$inr` is one name,
            // `1110$0000b` one number); a `$` that stands alone is the
            // location counter. Surrounded by name characters: strip it
            // and keep scanning as one word.
            let prev_name = i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
            let next_name = chars
                .get(i + 1)
                .is_some_and(|n| n.is_ascii_alphanumeric() || *n == '_');
            if !(prev_name && next_name) {
                out.push(Tok::Dollar);
                i += 1;
                continue;
            }
            // fall through: the word scan below crosses the `$`
        }
        if c == '\'' {
            // A character literal: exactly one character between quotes.
            if i + 2 >= chars.len() || chars[i + 2] != '\'' {
                return Err("character literal must be exactly one character".into());
            }
            out.push(Tok::Num(chars[i + 1] as i32));
            i += 3;
            continue;
        }
        if c.is_ascii_alphanumeric() || c == '_' || c == '$' {
            let start = i;
            while i < chars.len()
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_' || chars[i] == '$')
            {
                i += 1;
            }
            // The `$` characters never enter the word (TDOLL).
            let word: String = chars[start..i]
                .iter()
                .copied()
                .filter(|&c| c != '$')
                .collect();
            let up = word.to_ascii_uppercase();
            match up.as_str() {
                "AND" | "OR" | "XOR" | "MOD" | "NOT" | "SHL" | "SHR" => out.push(Tok::Word(up)),
                // The DRI operand scan checks the symbol table before
                // parsing numbers (AS4SEAR: LOOKUP before the radix
                // scan), so a trailing-H word that names a label —
                // `addh` in OS2CCP.ASM — is the symbol, not 0ADDH.
                _ => match lookup(&up) {
                    Some(v) => out.push(Tok::Num(v)),
                    None => match parse_number(&word) {
                        Some(n) => out.push(Tok::Num(n)),
                        // A word that starts with a digit was typed as a
                        // number (Intel labels cannot start with one); if it
                        // is not a valid literal, name the category the user
                        // needs — not "undefined symbol".
                        None if word.starts_with(|c: char| c.is_ascii_digit()) => {
                            return Err(format!("invalid number '{word}'"));
                        }
                        // Symbol names are case-insensitive: store them upper.
                        None => out.push(Tok::Ident(up)),
                    },
                },
            }
            continue;
        }
        if matches!(c, '+' | '-' | '*' | '/' | '(' | ')') {
            out.push(Tok::Op(c));
            i += 1;
            continue;
        }
        return Err(format!("unexpected character '{c}' in expression"));
    }
    Ok(out)
}

/// Parse an Intel-style numeric literal: trailing H/O/Q/B selects the
/// radix, otherwise decimal. Returns None when `s` is not a literal.
pub fn parse_number(s: &str) -> Option<i32> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    let (digits, radix) = match s.as_bytes().last().copied() {
        Some(b'H') | Some(b'h') => (&s[..s.len() - 1], 16),
        Some(b'O') | Some(b'o') | Some(b'Q') | Some(b'q') => (&s[..s.len() - 1], 8),
        Some(b'B') | Some(b'b') => (&s[..s.len() - 1], 2),
        _ => (s, 10),
    };
    if digits.is_empty() {
        return None;
    }
    let valid = match radix {
        16 => digits.chars().all(|c| c.is_ascii_hexdigit()),
        8 => digits.chars().all(|c| ('0'..='7').contains(&c)),
        2 => digits.chars().all(|c| c == '0' || c == '1'),
        _ => digits.chars().all(|c| c.is_ascii_digit()),
    };
    if !valid {
        return None;
    }
    i32::from_str_radix(digits, radix).ok()
}

/// A parser over a token slice (recursive descent).
struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    lookup: &'a dyn Fn(&str) -> Option<i32>,
    dollar: i32,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn bump(&mut self) -> Option<&Tok> {
        let t = self.toks.get(self.pos);
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn expect_op(&mut self, c: char) -> Result<(), String> {
        match self.bump() {
            Some(Tok::Op(o)) if *o == c => Ok(()),
            _ => Err(format!("expected '{c}' in expression")),
        }
    }

    fn expr(&mut self) -> Result<i32, String> {
        self.or_expr()
    }
    fn or_expr(&mut self) -> Result<i32, String> {
        let mut lhs = self.xor_expr()?;
        while self.peek() == Some(&Tok::Word("OR".into())) {
            self.bump();
            lhs |= self.xor_expr()?;
        }
        Ok(lhs)
    }
    fn xor_expr(&mut self) -> Result<i32, String> {
        let mut lhs = self.and_expr()?;
        while self.peek() == Some(&Tok::Word("XOR".into())) {
            self.bump();
            lhs ^= self.and_expr()?;
        }
        Ok(lhs)
    }
    fn and_expr(&mut self) -> Result<i32, String> {
        let mut lhs = self.not_expr()?;
        while self.peek() == Some(&Tok::Word("AND".into())) {
            self.bump();
            lhs &= self.not_expr()?;
        }
        Ok(lhs)
    }
    /// Unary NOT binds tighter than AND: 16-bit complement (DRI's EXP16).
    fn not_expr(&mut self) -> Result<i32, String> {
        if self.peek() == Some(&Tok::Word("NOT".into())) {
            self.bump();
            return Ok((!self.not_expr()?) & 0xFFFF);
        }
        self.add_expr()
    }
    fn add_expr(&mut self) -> Result<i32, String> {
        let mut lhs = self.mul_expr()?;
        loop {
            match self.peek() {
                Some(Tok::Op('+')) => {
                    self.bump();
                    lhs = lhs.wrapping_add(self.mul_expr()?);
                }
                Some(Tok::Op('-')) => {
                    self.bump();
                    lhs = lhs.wrapping_sub(self.mul_expr()?);
                }
                _ => break,
            }
        }
        Ok(lhs)
    }
    fn mul_expr(&mut self) -> Result<i32, String> {
        let mut lhs = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Op('*')) => {
                    self.bump();
                    lhs = lhs.wrapping_mul(self.unary()?);
                }
                Some(Tok::Op('/')) => {
                    self.bump();
                    let rhs = self.unary()?;
                    if rhs == 0 {
                        return Err("division by zero in expression".into());
                    }
                    lhs /= rhs;
                }
                Some(Tok::Word(w)) if w == "MOD" => {
                    self.bump();
                    let rhs = self.unary()?;
                    if rhs == 0 {
                        return Err("modulo by zero in expression".into());
                    }
                    lhs %= rhs;
                }
                Some(Tok::Word(w)) if w == "SHL" || w == "SHR" => {
                    let shl = w == "SHL";
                    self.bump();
                    let n = self.unary()?;
                    if !(0..=16).contains(&n) {
                        return Err(format!("shift count {n} out of range (0-16)"));
                    }
                    lhs = if shl {
                        (((lhs as u32) << n) & 0xFFFF) as i32
                    } else {
                        ((lhs as u32 >> n) & 0xFFFF) as i32
                    };
                }
                _ => break,
            }
        }
        Ok(lhs)
    }
    fn unary(&mut self) -> Result<i32, String> {
        if self.peek() == Some(&Tok::Op('-')) {
            self.bump();
            return Ok(self.unary()?.wrapping_neg());
        }
        if self.peek() == Some(&Tok::Op('+')) {
            self.bump();
        }
        self.primary()
    }
    fn primary(&mut self) -> Result<i32, String> {
        // Take the token by value so no borrow of `self` outlives it.
        let tok = self.toks.get(self.pos).cloned();
        if tok.is_some() {
            self.pos += 1;
        }
        match tok {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::Dollar) => Ok(self.dollar),
            Some(Tok::Ident(name)) => {
                (self.lookup)(name.as_str()).ok_or_else(|| format!("undefined symbol '{name}'"))
            }
            Some(Tok::Op('(')) => {
                let v = self.expr()?;
                self.expect_op(')')?;
                Ok(v)
            }
            other => Err(format!("unexpected token {other:?} in expression")),
        }
    }
}

/// Evaluate expression `src` against `lookup` (symbol name -> value);
/// `dollar` is the value `$` stands for (the location counter).
pub fn eval(src: &str, lookup: &dyn Fn(&str) -> Option<i32>, dollar: i32) -> Result<i32, String> {
    let toks = tokenize(src, lookup)?;
    if toks.is_empty() {
        return Err("empty expression".into());
    }
    let mut p = Parser {
        toks: &toks,
        pos: 0,
        lookup,
        dollar,
    };
    let v = p.expr()?;
    if p.pos != toks.len() {
        return Err("trailing tokens in expression".into());
    }
    Ok(v)
}
