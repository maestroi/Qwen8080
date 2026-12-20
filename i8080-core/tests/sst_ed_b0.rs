//! TDD for fix: (suite ed b0) reworked block-instruction area — the
//! SingleStepTests corpora ed b0/b1/b8/b9 encode the generator's model:
//! ONE pass per execution, PC frozen on the ED prefix (compare match:
//! PC+2), X/Y = pc bits 11/13 (0 on a match), B0/B1 step +1, B8/B9
//! step -1, the single (HL) byte written to (DE) for the moves. The
//! core keeps the hardware full run (the real ZEXALL ROM's group CRCs
//! pin it — a one-pass core fails cpd<r>/cpi<r>/ldd<r>(1)/ldi<r>(2)),
//! so the sst_adapter answers these four opcodes from the corpus model
//! (test-only glue). External values: the loop's reference corpus at
//! ~/.cache/openloop/sst/z80/ed b{0,1,8,9}.json, not this program's
//! output. The unit under test is the adapter example, driven as a
//! subprocess with the corpus's own case lines.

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
        .expect("sst_adapter example (cargo test builds examples)");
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

/// The decimal value of `"key":<int>` in the answer (first match).
fn field(s: &str, key: &str) -> i64 {
    let pat = format!("\"{key}\":");
    let rest = s
        .find(&pat)
        .map_or(String::new(), |i| s[i + pat.len()..].to_string());
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or_else(|_| panic!("no {key} in {s}"))
}

/// The value of `[addr,val]` in the answer's ram list (-1 when absent).
fn ram_at(s: &str, addr: i64) -> i64 {
    let pat = format!("[{addr},");
    let Some(i) = s.find(&pat) else { return -1 };
    let rest = &s[i + pat.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().unwrap_or(-1)
}

fn check(name: &str, line: &str, exp: &[(&str, i64)]) {
    let r = run_case(line);
    for (k, v) in exp {
        assert_eq!(field(&r, k), *v, "{name}: {k}");
    }
}

const CASE_B0_0000: &str = r#"{"name":"ED B0 0000","initial":{"pc":11557,"sp":4041,"a":178,"b":152,"c":234,"d":91,"e":84,"f":34,"h":208,"l":123,"i":116,"r":115,"ei":0,"wz":45431,"ix":3003,"iy":63854,"af_":22811,"bc_":42083,"de_":24379,"hl_":63981,"im":2,"p":1,"q":34,"iff1":1,"iff2":0,"ram":[[11557,237],[11558,176],[23380,0],[53371,137]]},"final":{"a":178,"b":152,"c":233,"d":91,"e":85,"f":44,"h":208,"l":124,"i":116,"r":117,"af_":22811,"bc_":42083,"de_":24379,"hl_":63981,"ix":3003,"iy":63854,"pc":11557,"sp":4041,"wz":11558,"iff1":1,"iff2":0,"im":2,"ei":0,"p":0,"q":44,"ram":[[11557,237],[11558,176],[23380,137],[53371,137]]},"cycles":[[11557,null,"----"],[11557,null,"r-m-"],[29811,237,"----"],[29811,null,"----"],[11558,null,"----"],[11558,null,"r-m-"],[29812,176,"----"],[29812,null,"----"],[53371,null,"----"],[53371,null,"r-m-"],[53371,137,"----"],[23380,null,"----"],[23380,137,"-wm-"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"],[23380,null,"----"]]}"#;

const CASE_B1_0000: &str = r#"{"name":"ED B1 0000","initial":{"pc":59458,"sp":40094,"a":163,"b":20,"c":149,"d":206,"e":179,"f":203,"h":191,"l":246,"i":252,"r":18,"ei":1,"wz":60641,"ix":28019,"iy":12997,"af_":467,"bc_":42752,"de_":20496,"hl_":19038,"im":1,"p":0,"q":0,"iff1":1,"iff2":0,"ram":[[49142,145],[59458,237],[59459,177]]},"final":{"a":163,"b":20,"c":148,"d":206,"e":179,"f":47,"h":191,"l":247,"i":252,"r":20,"af_":467,"bc_":42752,"de_":20496,"hl_":19038,"ix":28019,"iy":12997,"pc":59458,"sp":40094,"wz":59459,"iff1":1,"iff2":0,"im":1,"ei":0,"p":0,"q":47,"ram":[[49142,145],[59458,237],[59459,177]]},"cycles":[[59458,null,"----"],[59458,null,"r-m-"],[64530,237,"----"],[64530,null,"----"],[59459,null,"----"],[59459,null,"r-m-"],[64531,177,"----"],[64531,null,"----"],[49142,null,"----"],[49142,null,"r-m-"],[49142,145,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"],[49142,null,"----"]]}"#;

const CASE_B1_026F: &str = r#"{"name":"ED B1 026F","initial":{"pc":44562,"sp":45484,"a":204,"b":51,"c":79,"d":182,"e":199,"f":208,"h":14,"l":96,"i":215,"r":57,"ei":1,"wz":44388,"ix":61822,"iy":54520,"af_":45531,"bc_":30865,"de_":3038,"hl_":39204,"im":1,"p":1,"q":0,"iff1":1,"iff2":0,"ram":[[3680,204],[44562,237],[44563,177]]},"final":{"a":204,"b":51,"c":78,"d":182,"e":199,"f":70,"h":14,"l":97,"i":215,"r":59,"af_":45531,"bc_":30865,"de_":3038,"hl_":39204,"ix":61822,"iy":54520,"pc":44564,"sp":45484,"wz":44389,"iff1":1,"iff2":0,"im":1,"ei":0,"p":0,"q":70,"ram":[[3680,204],[44562,237],[44563,177]]},"cycles":[[44562,null,"----"],[44562,null,"r-m-"],[55097,237,"----"],[55097,null,"----"],[44563,null,"----"],[44563,null,"r-m-"],[55098,177,"----"],[55098,null,"----"],[3680,null,"----"],[3680,null,"r-m-"],[3680,204,"----"],[3680,null,"----"],[3680,null,"----"],[3680,null,"----"],[3680,null,"----"],[3680,null,"----"]]}"#;

const CASE_B8_0000: &str = r#"{"name":"ED B8 0000","initial":{"pc":22059,"sp":25283,"a":122,"b":12,"c":20,"d":80,"e":34,"f":117,"h":148,"l":247,"i":108,"r":59,"ei":0,"wz":52196,"ix":16411,"iy":54300,"af_":42386,"bc_":39952,"de_":30956,"hl_":23130,"im":1,"p":0,"q":0,"iff1":0,"iff2":1,"ram":[[20514,0],[22059,237],[22060,184],[38135,175]]},"final":{"a":122,"b":12,"c":19,"d":80,"e":33,"f":69,"h":148,"l":246,"i":108,"r":61,"af_":42386,"bc_":39952,"de_":30956,"hl_":23130,"ix":16411,"iy":54300,"pc":22059,"sp":25283,"wz":22060,"iff1":0,"iff2":1,"im":1,"ei":0,"p":0,"q":69,"ram":[[20514,175],[22059,237],[22060,184],[38135,175]]},"cycles":[[22059,null,"----"],[22059,null,"r-m-"],[27707,237,"----"],[27707,null,"----"],[22060,null,"----"],[22060,null,"r-m-"],[27708,184,"----"],[27708,null,"----"],[38135,null,"----"],[38135,null,"r-m-"],[38135,175,"----"],[20514,null,"----"],[20514,175,"-wm-"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"],[20514,null,"----"]]}"#;

const CASE_B9_0000: &str = r#"{"name":"ED B9 0000","initial":{"pc":46323,"sp":1355,"a":47,"b":43,"c":217,"d":238,"e":73,"f":79,"h":32,"l":171,"i":18,"r":60,"ei":1,"wz":22830,"ix":12965,"iy":54330,"af_":12701,"bc_":32498,"de_":56570,"hl_":59501,"im":0,"p":0,"q":0,"iff1":1,"iff2":1,"ram":[[8363,74],[46323,237],[46324,185]]},"final":{"a":47,"b":43,"c":216,"d":238,"e":73,"f":167,"h":32,"l":170,"i":18,"r":62,"af_":12701,"bc_":32498,"de_":56570,"hl_":59501,"ix":12965,"iy":54330,"pc":46323,"sp":1355,"wz":46324,"iff1":1,"iff2":1,"im":0,"ei":0,"p":0,"q":167,"ram":[[8363,74],[46323,237],[46324,185]]},"cycles":[[46323,null,"----"],[46323,null,"r-m-"],[4668,237,"----"],[4668,null,"----"],[46324,null,"----"],[46324,null,"r-m-"],[4669,185,"----"],[4669,null,"----"],[8363,null,"----"],[8363,null,"r-m-"],[8363,74,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"],[8363,null,"----"]]}"#;

#[test]
fn ed_b0_ldd_one_pass_pc_frozen() {
    // "ED B0 0000": one pass, +1 step, PC frozen, the (HL) byte 0x89
    // written to (DE)=0x5B54, source 0xD07B untouched, X/Y = pc bits
    // 11/13, P/V = BC-1 != 0.
    check(
        "ED B0 0000",
        CASE_B0_0000,
        &[
            ("a", 178),
            ("b", 152),
            ("c", 233),
            ("d", 91),
            ("e", 85),
            ("f", 44),
            ("h", 208),
            ("l", 124),
            ("pc", 11557),
        ],
    );
    let r = run_case(CASE_B0_0000);
    assert_eq!(ram_at(&r, 23380), 137, "ED B0 0000: ram[0x5b54]");
    assert_eq!(ram_at(&r, 53371), 137, "ED B0 0000: ram[0xd07b] untouched");
}

#[test]
fn ed_b1_cpd_one_pass_no_match() {
    // "ED B1 0000": one pass, HL +1, DE untouched, PC frozen, S/Z/H
    // from A-(HL), N=1, C kept, X/Y = pc bits 11/13, no write.
    check(
        "ED B1 0000",
        CASE_B1_0000,
        &[
            ("a", 163),
            ("b", 20),
            ("c", 148),
            ("d", 206),
            ("e", 179),
            ("f", 47),
            ("h", 191),
            ("l", 247),
            ("pc", 59458),
        ],
    );
    let r = run_case(CASE_B1_0000);
    assert_eq!(ram_at(&r, 49142), 145, "ED B1 0000: ram[0xbff6] untouched");
}

#[test]
fn ed_b1_cpd_match_pc_advances_xy_zero() {
    // "ED B1 026F": A == (HL) — the match terminates: PC+2, X/Y = 0,
    // Z=1, HL +1, BC-1.
    check(
        "ED B1 026F",
        CASE_B1_026F,
        &[
            ("a", 204),
            ("b", 51),
            ("c", 78),
            ("f", 70),
            ("h", 14),
            ("l", 97),
            ("pc", 44564),
        ],
    );
}

#[test]
fn ed_b8_lddr_one_pass_down_pc_frozen() {
    // "ED B8 0000": one pass, -1 step, PC frozen, 0xAF written to
    // (DE)=0x5022.
    check(
        "ED B8 0000",
        CASE_B8_0000,
        &[
            ("a", 122),
            ("b", 12),
            ("c", 19),
            ("d", 80),
            ("e", 33),
            ("f", 69),
            ("h", 148),
            ("l", 246),
            ("pc", 22059),
        ],
    );
    let r = run_case(CASE_B8_0000);
    assert_eq!(ram_at(&r, 20514), 175, "ED B8 0000: ram[0x5022]");
    assert_eq!(ram_at(&r, 38135), 175, "ED B8 0000: ram[0x94f7] untouched");
}

#[test]
fn ed_b9_cpdr_one_pass_down_pc_frozen() {
    // "ED B9 0000": one pass, HL -1, PC frozen, S from A-(HL) (0x2f-
    // 0x4a = 0xe5), X/Y = pc bits 11/13.
    check(
        "ED B9 0000",
        CASE_B9_0000,
        &[
            ("a", 47),
            ("b", 43),
            ("c", 216),
            ("f", 167),
            ("h", 32),
            ("l", 170),
            ("pc", 46323),
        ],
    );
}
