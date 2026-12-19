//! TDD for fix: suite 3f — the UNPREFIXED CCF's X/Y depend on the
//! generator's internal Q: with Q != 0 the clear wins and X/Y = A's bits
//! 3/5; with Q == 0 the clear is skipped and X/Y = oldX|A3, oldY|A5 —
//! with C=~C, H=old C, N=0, S/Z/PV untouched and A/AF' never swapped
//! (verified 1000/1000 over the 3f corpus: 0 violations of that rule on
//! the case's initial `q`, 528 of them q=0; same mechanism as SCF/37).
//! Corpus cases: "3F 0001" (q=0, a=0x9E A3=1 A5=0, f=0xFC X=1 Y=1 C=0 ->
//! f=0xED: X kept, Y = 1|0 = 1, C=1, H=old C=0) and "3F 0000" (q=244,
//! a=0x97 A3=A5=0, f=0xF4 X=0 Y=1 C=0 -> f=0xC5: both cleared to A's
//! bits). External values: the loop's reference corpus at
//! ~/.cache/openloop/sst/z80/3f.json, not this program's output. The unit
//! under test is the adapter example itself, driven as a subprocess with
//! the corpus's own case line.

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

const CASE_0001: &str = r#"{"name":"3F 0001","initial":{"pc":51824,"sp":57507,"a":158,"b":68,"c":104,"d":45,"e":145,"f":252,"h":202,"l":45,"i":198,"r":35,"ei":1,"wz":64626,"ix":32188,"iy":4568,"af_":24628,"bc_":527,"de_":48774,"hl_":17640,"im":1,"p":1,"q":0,"iff1":1,"iff2":1,"ram":[[51824,63]]}}"#;

const CASE_0000: &str = r#"{"name":"3F 0000","initial":{"pc":5324,"sp":38707,"a":151,"b":84,"c":192,"d":145,"e":49,"f":244,"h":27,"l":82,"i":103,"r":115,"ei":0,"wz":42549,"ix":59979,"iy":16694,"af_":56287,"bc_":18757,"de_":52102,"hl_":38784,"im":1,"p":0,"q":244,"iff1":0,"iff2":0,"ram":[[5324,63]]}}"#;

#[test]
fn ccf_q_depends_on_seeded_q() {
    // "3F 0001": q=0 -> the clear is skipped: X = 1|1 = 1, Y = 1|0 = 1,
    // C=1, H=old C=0, PV kept -> f=0xED (the old core's plain X/Y=A bits
    // gave 0xCD: Y cleared).
    let r = run_case(CASE_0001);
    assert_eq!(field(&r, "f"), 0xED, "q=0 CCF must keep old X/Y OR'd: {r}");
    assert_eq!(field(&r, "a"), 158, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 24628, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 51825, "PC advances 1: {r}");
    // "3F 0000": q=244 != 0 -> the clear runs: X = A3 = 0, Y = A5 = 0,
    // C=1, H=old C=0, PV kept -> f=0xC5.
    let r = run_case(CASE_0000);
    assert_eq!(
        field(&r, "f"),
        0xC5,
        "q!=0 CCF must clear X/Y to A's bits: {r}"
    );
    assert_eq!(field(&r, "a"), 151, "A must not swap: {r}");
    assert_eq!(field(&r, "pc"), 5325, "PC advances 1: {r}");
}
