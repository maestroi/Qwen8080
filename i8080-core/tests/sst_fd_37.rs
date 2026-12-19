//! TDD for fix: suite fd 37 — SCF under a DD/FD prefix keeps the OLD X/Y
//! bits OR'd with A's: the SingleStepTests generator's `SCF` skips its
//! `X = Y = 0` clear when `prefix` is 0xDD/0xFD, then sets
//! `X = (F|A) bit 3`, `Y = (F|A) bit 5` — so X/Y = oldX|A3, oldY|A5 —
//! while C=1, N=H=0 and S/Z/PV are untouched, and A/AF' never swap
//! (verified 1000/1000 over the fd 37 corpus: C=1/N=0/H=0/S,Z,PV same,
//! X=oldX|A3, Y=oldY|A5 all hold on every case). Corpus cases:
//! "FD 37 0000" (a=0xA2 with A3=0, f=0x88 with X=1 -> f=0xA9: X kept)
//! and "FD 37 0003" (q=0, a=0x03, f=0x5E with X=1 -> f=0x4D). External
//! values: the loop's reference corpus at ~/.cache/openloop/sst/z80/
//! fd 37.json, not this program's output. The unit under test is the
//! adapter example itself, driven as a subprocess with the corpus's own
//! case line.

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

const CASE_0000: &str = r#"{"name":"FD 37 0000","initial":{"pc":34471,"sp":35266,"a":162,"b":0,"c":157,"d":80,"e":122,"f":136,"h":222,"l":13,"i":74,"r":53,"ei":1,"wz":12873,"ix":58503,"iy":44472,"af_":59276,"bc_":65165,"de_":27356,"hl_":62370,"im":2,"p":0,"q":136,"iff1":0,"iff2":0,"ram":[[34471,253],[34472,55]]}}"#;

const CASE_0003: &str = r#"{"name":"FD 37 0003","initial":{"pc":61380,"sp":3120,"a":3,"b":248,"c":151,"d":24,"e":219,"f":94,"h":12,"l":11,"i":248,"r":31,"ei":1,"wz":32668,"ix":54967,"iy":33953,"af_":45868,"bc_":48561,"de_":48889,"hl_":40118,"im":0,"p":0,"q":0,"iff1":0,"iff2":1,"ram":[[61380,253],[61381,55]]}}"#;

#[test]
fn scf_under_fd_prefix_keeps_old_xy() {
    // "FD 37 0000": a=0xA2 (A3=0, A5=1), f=0x88 (X=1, Y=0, H=1) ->
    // X = 1|0 = 1, Y = 0|1 = 1, C=1, H=0 -> f=0xA9; A/AF' never swap.
    let r = run_case(CASE_0000);
    assert_eq!(
        field(&r, "f"),
        0xA9,
        "FD 37 must keep old X and OR in A's bits 3/5: {r}"
    );
    assert_eq!(field(&r, "a"), 0xA2, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 59276, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 34473, "PC advances 2: {r}");
    // "FD 37 0003": q=0 (the prefixed rule ignores Q), a=0x03 (A3=A5=0),
    // f=0x5E (X=1, Y=0) -> f=0x4D: X kept, Y kept 0, C=1, H=0.
    let r = run_case(CASE_0003);
    assert_eq!(
        field(&r, "f"),
        0x4D,
        "FD 37 must keep old X even with q=0: {r}"
    );
    assert_eq!(field(&r, "a"), 0x03, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 45868, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 61382, "PC advances 2: {r}");
}
