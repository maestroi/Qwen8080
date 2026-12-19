//! TDD for fix: suite dd 3f — CCF under a DD/FD prefix keeps the OLD X/Y
//! bits OR'd with A's, exactly like SCF (fd 37): the SingleStepTests
//! generator's CCF skips its X/Y handling for the 0xDD/0xFD prefix, so
//! X = oldX|A3, Y = oldY|A5, C = ~old C, H = old C, N = 0, S/Z/PV
//! untouched, A/AF' never swap (verified 1000/1000 over the dd 3f
//! corpus: X=oldX|A3 and Y=oldY|A5 hold on every case, C inverted,
//! H=old C, N=0, S/Z/PV same, A unchanged, PC +2, r +2). Corpus cases:
//! "DD 3F 0001" (a=0x14 A3=0, f=0x59 X=1 C=1, q=0 -> f=0x58: X kept,
//! C flipped) and "DD 3F 000D" (a=0x5A A3=1, f=0x26 X=0, q=0 -> f=0x2D:
//! X set from A3). External values: the loop's reference corpus at
//! ~/.cache/openloop/sst/z80/dd 3f.json, not this program's output.
//! The unit under test is the adapter example driven as a subprocess.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn run_case(line: &str) -> String {
    let exe = std::env::current_exe().expect("test exe path");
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
        .expect("sst_adapter example");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(format!("{line}\n").as_bytes())
        .unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());
    let mut out = String::new();
    reader.read_line(&mut out).unwrap();
    let status = child.wait().unwrap();
    assert!(status.success(), "adapter exited {status}");
    out
}

fn field(s: &str, key: &str) -> i64 {
    let pat = format!("\"{key}\":");
    let rest = s
        .find(&pat)
        .map_or(String::new(), |i| s[i + pat.len()..].to_string());
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or_else(|_| panic!("no {key} in {s}"))
}

const CASE_0001: &str = r#"{"name":"DD 3F 0001","initial":{"pc":31947,"sp":63190,"a":20,"b":255,"c":2,"d":237,"e":254,"f":89,"h":81,"l":114,"i":75,"r":42,"ei":1,"wz":14699,"ix":31452,"iy":63491,"af_":56424,"bc_":27535,"de_":6267,"hl_":54018,"im":1,"p":1,"q":0,"iff1":1,"iff2":0,"ram":[[31947,221],[31948,63]]}}"#;

const CASE_000D: &str = r#"{"name":"DD 3F 000D","initial":{"pc":61562,"sp":3663,"a":90,"b":76,"c":195,"d":121,"e":51,"f":38,"h":212,"l":204,"i":208,"r":71,"ei":0,"wz":32611,"ix":10484,"iy":15904,"af_":57109,"bc_":8167,"de_":29775,"hl_":11895,"im":1,"p":0,"q":0,"iff1":1,"iff2":0,"ram":[[61562,221],[61563,63]]}}"#;

#[test]
fn ccf_under_dd_prefix_keeps_old_xy() {
    // "DD 3F 0001": a=0x14 (A3=0), f=0x59 (X=1, H=1, C=1) -> X kept 1,
    // Y kept 0, C=0, H=old C=1, N=0 -> f=0x58; A/AF' never swap.
    let r = run_case(CASE_0001);
    assert_eq!(
        field(&r, "f"),
        0x58,
        "DD 3F must keep old X and OR in A's bits 3/5: {r}"
    );
    assert_eq!(field(&r, "a"), 0x14, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 56424, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 31949, "PC advances 2: {r}");
    // "DD 3F 000D": q=0, a=0x5A (A3=1, A5=1), f=0x26 (X=0, Y=1, C=0) ->
    // X = 0|1 = 1, Y = 1|1 = 1, C=1, H=old C=0 -> f=0x2D.
    let r = run_case(CASE_000D);
    assert_eq!(
        field(&r, "f"),
        0x2D,
        "DD 3F must OR A's bits into the kept X/Y: {r}"
    );
    assert_eq!(field(&r, "a"), 0x5A, "A must not swap: {r}");
    assert_eq!(field(&r, "af_"), 57109, "AF' must not swap: {r}");
    assert_eq!(field(&r, "pc"), 61564, "PC advances 2: {r}");
}
