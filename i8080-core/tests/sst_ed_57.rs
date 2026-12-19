//! TDD for fix: suite ed 57 — the sst adapter must seed the case's I
//! register. SingleStepTests corpus "ED 57 0000" (i=0x98, iff1=0/iff2=1):
//! final a=0x98, f=0x8D (S=1, P/V=IFF2=1, C kept); "ED 57 0003"
//! (i=0xB1, iff1=1/iff2=0): final a=0xB1, f=0xA1 (P/V=IFF2=0 — proves
//! P/V comes from IFF2, not IFF1). External values: the loop's reference
//! corpus at ~/.cache/openloop/sst/z80/ed 57.json, not this program's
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

const CASE_0000: &str = r#"{"name":"ED 57 0000","initial":{"pc":26856,"sp":41970,"a":76,"b":35,"c":142,"d":130,"e":209,"f":19,"h":67,"l":224,"i":152,"r":127,"ei":1,"wz":13292,"ix":19523,"iy":51466,"af_":33274,"bc_":22546,"de_":5689,"hl_":50946,"im":0,"p":1,"q":0,"iff1":0,"iff2":1,"ram":[[26856,237],[26857,87]]}}"#;

const CASE_0003: &str = r#"{"name":"ED 57 0003","initial":{"pc":37864,"sp":12401,"a":42,"b":53,"c":13,"d":58,"e":149,"f":173,"h":251,"l":42,"i":177,"r":60,"ei":1,"wz":50374,"ix":43077,"iy":39322,"af_":50958,"bc_":7796,"de_":42812,"hl_":31773,"im":0,"p":0,"q":0,"iff1":1,"iff2":0,"ram":[[37864,237],[37865,87]]}}"#;

#[test]
fn ld_a_i_loads_i_with_pv_from_iff2() {
    // "ED 57 0000": IFF2=1 -> A=0x98, F=0x8D (S|P|C).
    let r = run_case(CASE_0000);
    assert_eq!(field(&r, "a"), 152, "a must load I: {r}");
    assert_eq!(field(&r, "f"), 141, "f must be S/Z/P(V=IFF2)/C: {r}");
    // "ED 57 0003": IFF1=1, IFF2=0 -> A=0xB1, F=0xA1 (P/V=0).
    let r = run_case(CASE_0003);
    assert_eq!(field(&r, "a"), 177, "a must load I: {r}");
    assert_eq!(field(&r, "f"), 161, "f must have P/V=IFF2=0: {r}");
}
