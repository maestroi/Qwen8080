//! TDD for fix: suite 37 — the UNPREFIXED SCF's X/Y depend on the
//! generator's internal Q: `SCF` clears `X = Y = 0` only when `Q != 0`,
//! then sets `X = (F|A) bit 3`, `Y = (F|A) bit 5`. So with Q != 0 the
//! clear wins and X/Y = A's bits 3/5; with Q == 0 the clear is skipped
//! and X/Y = oldX|A3, oldY|A5 — with C=1, N=H=0, S/Z/PV untouched and
//! A/AF' never swapped (verified 1000/1000 over the 37 corpus: 0
//! violations of that rule, using the case's initial `q`). Corpus
//! cases: "37 0000" (q=0, a=0x27 A3=0 A5=1, f=0x2C X=1 Y=1 -> f=0x2D:
//! X kept) and "37 0008" (q=120, a=0x46 A3=A5=0, f=0x78 X=1 Y=1 ->
//! f=0x41: both cleared to A's bits). External values: the loop's
//! reference corpus at ~/.cache/openloop/sst/z80/37.json, not this
//! program's output. The unit under test is the adapter example itself,
//! driven as a subprocess with the corpus's own case line.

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

const CASE_0000: &str = r#"{"name":"37 0000","initial":{"pc":17964,"sp":29544,"a":39,"b":5,"c":173,"d":51,"e":232,"f":44,"h":124,"l":26,"i":79,"r":44,"ei":0,"wz":63926,"ix":7850,"iy":64709,"af_":55250,"bc_":46441,"de_":54950,"hl_":12738,"im":0,"p":1,"q":0,"iff1":0,"iff2":1,"ram":[[17964,55]]}}"#;

const CASE_0008: &str = r#"{"name":"37 0008","initial":{"pc":50012,"sp":64942,"a":70,"b":155,"c":27,"d":119,"e":6,"f":120,"h":128,"l":208,"i":2,"r":87,"ei":1,"wz":51758,"ix":41633,"iy":5234,"af_":7479,"bc_":2860,"de_":36686,"hl_":7649,"im":1,"p":1,"q":120,"iff1":1,"iff2":1,"ram":[[50012,55]]}}"#;

#[test]
fn scf_q_depends_on_seeded_q() {
    // "37 0000": q=0 -> the clear is skipped: X = 1|0 = 1, Y = 1|1 = 1,
    // C=1, H=0 -> f=0x2D (the old core's plain X=A3 gave 0x25).
    let r = run_case(CASE_0000);
    assert_eq!(field(&r, "f"), 0x2D, "q=0 SCF must keep old X: {r}");
    assert_eq!(field(&r, "a"), 39, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 55250, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 17965, "PC advances 1: {r}");
    // "37 0008": q=120 != 0 -> the clear runs: X = A3 = 0, Y = A5 = 0,
    // Z kept, C=1 -> f=0x41.
    let r = run_case(CASE_0008);
    assert_eq!(
        field(&r, "f"),
        0x41,
        "q!=0 SCF must clear X/Y to A's bits: {r}"
    );
    assert_eq!(field(&r, "a"), 70, "A must not swap: {r}");
    assert_eq!(field(&r, "pc"), 50013, "PC advances 1: {r}");
}
