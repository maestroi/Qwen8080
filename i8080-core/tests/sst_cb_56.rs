//! TDD for fix: suite cb 56 — CB BIT b,(HL)'s X/Y flags come from the
//! generator's WZ high byte, not the operand or H: the SingleStepTests
//! generator's `BIT_o_irr` does `BIT(bit, read(addr))` (X/Y from the
//! operand) and then OVERWRITES X/Y with `setXY(readreg('WZH'))`, and for
//! a plain CB BIT b,(HL) WZ is never updated — it stays the case's seeded
//! `wz` (verified 8000/8000 over the cb 46/4e/56/5e/66/6e/76/7e corpora).
//! Corpus cases: "CB 56 0002" (M=0x1b at (HL)=0x8DB5, wz=0xB8D1 -> X/Y
//! from 0xB8: X=1, Y=1 -> f=0x7D) and "CB 56 0000" (M=0x83, wz=0x948E ->
//! 0x94: X=0, Y=1 -> f=0x54). External values: the loop's reference
//! corpus at ~/.cache/openloop/sst/z80/cb 56.json, not this program's
//! output. The unit under test is the adapter example itself, driven as a
//! subprocess with the corpus's own case line.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn run_case(line: &str) -> String {
    let exe = std::env::current_exe().expect("test exe path");
    // Walk up to the target/<profile> dir that holds examples/ (the test
    // exe's own path layout varies: deps/ or build/<pkg>/<hash>/out/).
    let bin = exe
        .ancestors()
        .map(|d| d.join("examples").join("sst_adapter"))
        .find(|p| p.exists())
        .unwrap_or_else(|| panic!("sst_adapter example not built (run cargo build -p i8080-core --example sst_adapter)"));
    let mut child = Command::new(bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("sst_adapter example (cargo test builds examples)");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{line}\n").as_bytes())
        .unwrap();
    // stdin closed here -> the adapter answers and exits at EOF.
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut out = String::new();
    reader.read_line(&mut out).unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "adapter exited {status}");
    out
}

/// The decimal value of `"key":<int>` in the answer (first match).
fn field(s: &str, key: &str) -> i64 {
    let pat = format!("\"{key}\":");
    let rest = s
        .find(&pat)
        .map_or(String::new(), |i| s[i + pat.len()..].to_string());
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or_else(|_| panic!("no {key} in {s}"))
}

const CASE_0002: &str = r#"{"name":"CB 56 0002","initial":{"pc":64520,"sp":43154,"a":5,"b":4,"c":213,"d":216,"e":209,"f":39,"h":141,"l":181,"i":170,"r":123,"ei":0,"wz":47313,"ix":57252,"iy":43331,"af_":52855,"bc_":56256,"de_":35201,"hl_":34168,"im":0,"p":1,"q":39,"iff1":0,"iff2":1,"ram":[[36277,27],[64520,203],[64521,86]]}}"#;

const CASE_0000: &str = r#"{"name":"CB 56 0000","initial":{"pc":8300,"sp":9209,"a":11,"b":146,"c":58,"d":14,"e":197,"f":232,"h":212,"l":42,"i":250,"r":69,"ei":0,"wz":38030,"ix":6235,"iy":14357,"af_":34910,"bc_":36891,"de_":25337,"hl_":49470,"im":2,"p":1,"q":0,"iff1":1,"iff2":1,"ram":[[8300,203],[8301,86],[54314,131]]}}"#;

#[test]
fn bit_hl_xy_come_from_wz_high_byte() {
    // "CB 56 0002": BIT 6,(HL), M=0x1b -> Z=1; wz hi=0xB8 -> X=1, Y=1;
    // C kept from 0x27 (C=1) -> f=0x7D.
    let r = run_case(CASE_0002);
    assert_eq!(
        field(&r, "f"),
        0x7D,
        "f must take X/Y from the WZ high byte: {r}"
    );
    // "CB 56 0000": BIT 6,(HL), M=0x83 -> Z=1; wz hi=0x94 -> X=0, Y=1;
    // C kept (C=0) -> f=0x54.
    let r = run_case(CASE_0000);
    assert_eq!(
        field(&r, "f"),
        0x54,
        "f must take X/Y from the WZ high byte: {r}"
    );
}
