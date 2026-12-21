//! Expression tokenizer, parser and evaluator for Z80 source.
//!
//! Numbers: `0xNN`, `NNh`, `%NN`, `0bNN`, decimal; `'A'` is a character
//! code; `$` is the location counter. Operators: unary `+`/`-`, binary
//! `+ - * / << >> & ^ |`, parentheses. Symbols are case-insensitive.

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Num(i64),
    Ident(String),
    Dollar,
    Plus,
    Minus,
    Star,
    Slash,
    Amp,
    Pipe,
    Caret,
    Shl,
    Shr,
    LParen,
    RParen,
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '.'
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

fn parse_word_number(word: &str) -> Option<i64> {
    let w = word.trim();
    if w.is_empty() {
        return None;
    }
    if let Some(hex) = w.strip_prefix("0x").or_else(|| w.strip_prefix("0X")) {
        if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return i64::from_str_radix(hex, 16).ok();
        }
        return None;
    }
    if let Some(bin) = w.strip_prefix("0b").or_else(|| w.strip_prefix("0B")) {
        if !bin.is_empty() && bin.chars().all(|c| c == '0' || c == '1') {
            return i64::from_str_radix(bin, 2).ok();
        }
        return None;
    }
    if let Some(hex) = w.strip_suffix('h').or_else(|| w.strip_suffix('H')) {
        if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return i64::from_str_radix(hex, 16).ok();
        }
        return None;
    }
    if w.chars().all(|c| c.is_ascii_digit()) {
        return w.parse::<i64>().ok();
    }
    None
}

fn tokenize(s: &str) -> Result<Vec<Tok>, String> {
    let chars: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '\'' {
            // A character literal: exactly one character between quotes.
            if i + 2 >= chars.len() || chars[i + 2] != '\'' {
                return Err("character literal must be exactly one character".into());
            }
            out.push(Tok::Num(chars[i + 1] as i64));
            i += 3;
            continue;
        }
        if c == '$' {
            out.push(Tok::Dollar);
            i += 1;
            continue;
        }
        if c == '%' {
            let start = i + 1;
            let mut j = start;
            while j < chars.len() && (chars[j] == '0' || chars[j] == '1') {
                j += 1;
            }
            if j == start {
                return Err("expected binary digits after '%'".into());
            }
            let digits: String = chars[start..j].iter().collect();
            let v = i64::from_str_radix(&digits, 2).map_err(|e| e.to_string())?;
            out.push(Tok::Num(v));
            i = j;
            continue;
        }
        if c.is_ascii_digit() {
            let start = i;
            while i < chars.len() && (is_ident_char(chars[i])) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let v = parse_word_number(&word).ok_or_else(|| format!("invalid number '{word}'"))?;
            out.push(Tok::Num(v));
            continue;
        }
        if is_ident_start(c) {
            let start = i;
            while i < chars.len() && is_ident_char(chars[i]) {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            out.push(Tok::Ident(word.to_ascii_uppercase()));
            continue;
        }
        match c {
            '+' => out.push(Tok::Plus),
            '-' => out.push(Tok::Minus),
            '*' => out.push(Tok::Star),
            '/' => out.push(Tok::Slash),
            '&' => out.push(Tok::Amp),
            '|' => out.push(Tok::Pipe),
            '^' => out.push(Tok::Caret),
            '(' => out.push(Tok::LParen),
            ')' => out.push(Tok::RParen),
            '<' if chars.get(i + 1) == Some(&'<') => {
                out.push(Tok::Shl);
                i += 1;
            }
            '>' if chars.get(i + 1) == Some(&'>') => {
                out.push(Tok::Shr);
                i += 1;
            }
            _ => return Err(format!("unexpected character '{c}' in expression")),
        }
        i += 1;
    }
    Ok(out)
}

struct Parser<'a> {
    toks: &'a [Tok],
    pos: usize,
    lookup: &'a dyn Fn(&str) -> Option<i64>,
    dollar: i64,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }
    fn bump(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }
    fn expect_rparen(&mut self) -> Result<(), String> {
        match self.bump() {
            Some(Tok::RParen) => Ok(()),
            _ => Err("expected ')' in expression".into()),
        }
    }
    fn expr(&mut self) -> Result<i64, String> {
        self.or_expr()
    }
    fn or_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.xor_expr()?;
        while self.peek() == Some(&Tok::Pipe) {
            self.bump();
            lhs |= self.xor_expr()?;
        }
        Ok(lhs)
    }
    fn xor_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.and_expr()?;
        while self.peek() == Some(&Tok::Caret) {
            self.bump();
            lhs ^= self.and_expr()?;
        }
        Ok(lhs)
    }
    fn and_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.shift_expr()?;
        while self.peek() == Some(&Tok::Amp) {
            self.bump();
            lhs &= self.shift_expr()?;
        }
        Ok(lhs)
    }
    fn shift_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.add_expr()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Shl) => 1,
                Some(Tok::Shr) => 2,
                _ => break,
            };
            self.bump();
            let n = self.add_expr()?;
            if !(0..=63).contains(&n) {
                return Err(format!("shift count {n} out of range"));
            }
            lhs = if op == 1 {
                ((lhs as u64) << n) as i64
            } else {
                ((lhs as u64) >> n) as i64
            };
        }
        Ok(lhs)
    }
    fn add_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.mul_expr()?;
        loop {
            match self.peek() {
                Some(Tok::Plus) => {
                    self.bump();
                    lhs = lhs.wrapping_add(self.mul_expr()?);
                }
                Some(Tok::Minus) => {
                    self.bump();
                    lhs = lhs.wrapping_sub(self.mul_expr()?);
                }
                _ => break,
            }
        }
        Ok(lhs)
    }
    fn mul_expr(&mut self) -> Result<i64, String> {
        let mut lhs = self.unary()?;
        loop {
            match self.peek() {
                Some(Tok::Star) => {
                    self.bump();
                    lhs = lhs.wrapping_mul(self.unary()?);
                }
                Some(Tok::Slash) => {
                    self.bump();
                    let rhs = self.unary()?;
                    if rhs == 0 {
                        return Err("division by zero in expression".into());
                    }
                    lhs /= rhs;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }
    fn unary(&mut self) -> Result<i64, String> {
        match self.peek() {
            Some(Tok::Minus) => {
                self.bump();
                Ok(self.unary()?.wrapping_neg())
            }
            Some(Tok::Plus) => {
                self.bump();
                self.unary()
            }
            _ => self.primary(),
        }
    }
    fn primary(&mut self) -> Result<i64, String> {
        match self.bump() {
            Some(Tok::Num(n)) => Ok(n),
            Some(Tok::Dollar) => Ok(self.dollar),
            Some(Tok::Ident(name)) => {
                (self.lookup)(&name).ok_or_else(|| format!("undefined symbol '{name}'"))
            }
            Some(Tok::LParen) => {
                let v = self.expr()?;
                self.expect_rparen()?;
                Ok(v)
            }
            Some(t) => Err(format!("unexpected token {t:?} in expression")),
            None => Err("empty expression".into()),
        }
    }
}

/// Evaluate `src` against `lookup`; `dollar` is the location counter.
pub fn eval(src: &str, lookup: &dyn Fn(&str) -> Option<i64>, dollar: i64) -> Result<i64, String> {
    let toks = tokenize(src)?;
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

/// True when `src` is a plain numeric literal (used to recognise the
/// `JR -2` displacement shorthand).
pub fn is_number_literal(src: &str) -> bool {
    let s = src.trim();
    if s.is_empty() {
        return false;
    }
    let (neg, rest) = match s.strip_prefix('-') {
        Some(r) => (true, r.trim()),
        None => (false, s),
    };
    if rest.is_empty() {
        return false;
    }
    if neg {
        parse_word_number(rest).is_some()
    } else {
        parse_word_number(s).is_some()
    }
}
