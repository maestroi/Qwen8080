//! TDD for fix: suite ed 5f — R must increment once per M1 FETCH, so the
//! ED prefix's own fetch counts: LD A,R (ED 5F) is a 2-fetch instruction
//! and loads A with (seeded R + 2) & 0x7F. SingleStepTests corpus cases
//! "ED 5F 0000" (r=0x35, iff2=0 -> a=0x37, f=0x20) and "ED 5F 0001"
//! (r=0x0A, iff2=1 -> a=0x0C, f=0x0C — P/V=IFF2=1). External values: the
//! loop's reference corpus at ~/.cache/openloop/sst/z80/ed 5f.json, not
//! this program's output. The unit under test is the adapter example
//! itself, driven as a subprocess with the corpus's own case line.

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

const CASE_0000: &str = r#"{"name":"ED 5F 0000","initial":{"pc":4164,"sp":65423,"a":54,"b":214,"c":199,"d":106,"e":207,"f":18,"h":214,"l":80,"i":122,"r":53,"ei":1,"wz":54108,"ix":464,"iy":28528,"af_":34939,"bc_":46780,"de_":59190,"hl_":12953,"im":2,"p":0,"q":18,"iff1":0,"iff2":0,"ram":[[4164,237],[4165,95]]}}"#;

const CASE_0001: &str = r#"{"name":"ED 5F 0001","initial":{"pc":62098,"sp":1648,"a":195,"b":115,"c":63,"d":50,"e":230,"f":88,"h":77,"l":6,"i":224,"r":10,"ei":1,"wz":34967,"ix":64525,"iy":26366,"af_":3180,"bc_":18512,"de_":20375,"hl_":8017,"im":0,"p":0,"q":0,"iff1":0,"iff2":1,"ram":[[62098,237],[62099,95]]}}"#;

#[test]
fn ld_a_r_loads_r_incremented_per_fetch() {
    // "ED 5F 0000": r=0x35, 2 fetches -> A=0x37, F=0x20 (P/V=IFF2=0).
    let r = run_case(CASE_0000);
    assert_eq!(field(&r, "a"), 0x37, "a must load (r+2)&0x7F: {r}");
    assert_eq!(field(&r, "f"), 0x20, "f must carry P/V=IFF2=0: {r}");
    // "ED 5F 0001": r=0x0A, iff2=1 -> A=0x0C, F=0x0C (P/V=IFF2=1).
    let r = run_case(CASE_0001);
    assert_eq!(field(&r, "a"), 0x0C, "a must load (r+2)&0x7F: {r}");
    assert_eq!(field(&r, "f"), 0x0C, "f must carry P/V=IFF2=1: {r}");
}
