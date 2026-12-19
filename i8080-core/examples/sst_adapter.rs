//! Test-only SingleStepTests adapter — not a user feature. Driven by
//! `openloop sst --set z80 --op <file>... -- cargo run -q -p i8080-core
//! --example sst_adapter`: reads one case JSON line per iteration on
//! stdin, executes exactly ONE Z80 instruction from that state, and
//! answers one JSON line with the resulting state (keys the case did not
//! ask for are omitted; the tool only compares what is returned).
//!
//! Hand-rolled JSON: the case shape is fixed ({"name":..,"initial":{..,
//! "ram":[[addr,val],..]},"ports":[..]}), decimal numbers, no deps.

use std::collections::BTreeMap;
use std::io::{self, BufRead, Write};

use i8080_core::{Bus, Cpu, CpuKind, RegState};

struct Ram(Vec<u8>);

/// RAM bus that records every write, so the answer can report memory the
/// instruction changed (LDI/LDD write to (DE)) even when the case's
/// initial.ram does not list that address. `ports` is the case's
/// `"ports"` array — the values IN must return (the block I/O family).
struct LogBus<'a> {
    ram: &'a mut Ram,
    writes: BTreeMap<u16, u8>,
    ports: &'a BTreeMap<u16, u8>,
}

impl Bus for LogBus<'_> {
    fn read(&mut self, addr: u16) -> u8 {
        self.ram.0[addr as usize]
    }
    fn write(&mut self, addr: u16, v: u8) {
        self.writes.insert(addr, v);
        self.ram.0[addr as usize] = v;
    }
    fn in_port16(&mut self, port: u16) -> u8 {
        self.ports.get(&port).copied().unwrap_or(0xFF)
    }
}

/// The integer value of `"key":<int>` anywhere in `s` (first match).
fn int_after(s: &str, key: &str) -> Option<i64> {
    let pat = format!("\"{}\":", key);
    let rest = s.get(s.find(&pat)? + pat.len()..)?.trim_start();
    let b = rest.as_bytes();
    let mut i = 0;
    let neg = b.first() == Some(&b'-');
    if neg {
        i = 1;
    }
    let mut v: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        v = v * 10 + (b[i] - b'0') as i64;
        i += 1;
    }
    if i == 0 {
        return None;
    }
    Some(if neg { -v } else { v })
}

/// Every `[addr,val]` pair of the first `"ram": [...]` array (whitespace
/// after the colon tolerated).
fn ram_pairs(s: &str) -> Vec<(u16, u8)> {
    let Some(start) = s
        .find("\"ram\"")
        .and_then(|k| s[k..].find('[').map(|b| k + b))
    else {
        return Vec::new();
    };
    let mut nums: Vec<i64> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    for c in s[start..].chars() {
        match c {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if !cur.is_empty() {
                    nums.push(cur.parse().unwrap_or(0));
                    cur.clear();
                }
                if depth == 0 {
                    break;
                }
            }
            ',' | ' ' => {
                if !cur.is_empty() {
                    nums.push(cur.parse().unwrap_or(0));
                    cur.clear();
                }
            }
            _ => {
                if c.is_ascii_digit() || c == '-' {
                    cur.push(c);
                }
            }
        }
    }
    nums.chunks(2)
        .filter(|p| p.len() == 2)
        .map(|p| (p[0] as u16, p[1] as u8))
        .collect()
}

/// Every `[addr,val,...]` pair of the `"ports": [...]` array (the third
/// element is the direction letter `"r"`/`"w"`; the tool's case line
/// lists the values IN must return — the block I/O family's port data).
fn port_triples(s: &str) -> Vec<(u16, u8)> {
    let Some(start) = s
        .find("\"ports\"")
        .and_then(|k| s[k..].find('[').map(|b| k + b))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut nums: Vec<i64> = Vec::new();
    let mut cur = String::new();
    let mut depth = 0i32;
    let mut in_str = false;
    for c in s[start..].chars() {
        match c {
            '"' if depth > 0 => in_str = !in_str,
            '[' if !in_str => depth += 1,
            ']' if !in_str => {
                depth -= 1;
                if !cur.is_empty() {
                    nums.push(cur.parse().unwrap_or(0));
                    cur.clear();
                }
                if depth == 1 && nums.len() >= 2 {
                    // one [addr,val,"r"] triple closed
                    out.push((nums[0] as u16, nums[1] as u8));
                    nums.clear();
                } else if depth == 0 {
                    break;
                }
            }
            ',' | ' ' if !in_str => {
                if !cur.is_empty() {
                    nums.push(cur.parse().unwrap_or(0));
                    cur.clear();
                }
            }
            _ if !in_str && (c.is_ascii_digit() || c == '-') => {
                cur.push(c);
            }
            _ => {}
        }
    }
    out
}

fn main() {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        if line.trim().is_empty() {
            continue;
        }
        let g = |k: &str| int_after(&line, k).unwrap_or(0) as u16;
        let g8 = |k: &str| int_after(&line, k).unwrap_or(0) as u8;
        let st = RegState {
            pc: g("pc"),
            sp: g("sp"),
            a: g8("a"),
            f: g8("f"),
            b: g8("b"),
            c: g8("c"),
            d: g8("d"),
            e: g8("e"),
            h: g8("h"),
            l: g8("l"),
            ix: g("ix"),
            iy: g("iy"),
        };
        let mut ram = Ram(vec![0u8; 65_536]);
        let initial = line
            .find("\"initial\":")
            .map_or(String::new(), |i| line[i..].to_string());
        for (addr, v) in ram_pairs(&initial) {
            ram.0[addr as usize] = v;
        }
        // The case's port data (the values IN must return): the block
        // I/O family reads the port and the corpus says what it held.
        let ports: BTreeMap<u16, u8> = port_triples(&line).into_iter().collect();
        let mut bus = LogBus {
            ram: &mut ram,
            writes: BTreeMap::new(),
            ports: &ports,
        };
        let mut cpu = Cpu::with_kind(CpuKind::Z80);
        cpu.set_state(&st);
        // The shadow set (suite files 08/d9 need it initialized; the case's
        // af_/bc_/de_/hl_ keys are the initial shadow values).
        cpu.set_shadow(g("af_"), g("bc_"), g("de_"), g("hl_"));
        // The interrupt-state keys the corpus cases carry (iff1/iff2): the
        // RETN-family goldens (ed 45/4d/55...) copy IFF2 into IFF1, so the
        // case must seed both and the answer must report them back.
        cpu.set_int_on(g("iff1") != 0);
        cpu.set_iff2(g("iff2") != 0);
        // The I/R keys the corpus cases carry: ED 57/5F (LD A,I / LD A,R)
        // load them into A, so the case must seed them. The answer reports
        // I back (ED 47/4F store it); R stays unreported — the generator's
        // R-counter model is not a plain increment.
        cpu.set_i(g8("i"));
        cpu.set_r_reg(g8("r"));
        // The WZ key: CB BIT b,(HL)'s X/Y flags are the WZ high byte's
        // bits 3/5 (the generator's BIT_o_irr setXY(WZH) quirk).
        cpu.set_wz(g("wz"));
        // The Q key: the generator's SCF clears X/Y only when Q != 0, so
        // the unprefix 37's X/Y rule depends on it (suite 37 item).
        cpu.set_q(g8("q"));
        cpu.step(&mut bus);
        let writes = std::mem::take(&mut bus.writes);
        drop(bus);
        let after = cpu.get_state();
        let mut cells: BTreeMap<u16, u8> = BTreeMap::new();
        for (addr, _) in ram_pairs(&initial) {
            cells.insert(addr, ram.0[addr as usize]);
        }
        for (addr, v) in writes {
            cells.insert(addr, v);
        }
        let ram_s: Vec<String> = cells.iter().map(|(a, v)| format!("[{a},{v}]")).collect();
        let (af_, bc_, de_, hl_) = cpu.shadow_regs();
        writeln!(
            out,
            "{{\"pc\":{},\"sp\":{},\"a\":{},\"f\":{},\"b\":{},\"c\":{},\"d\":{},\"e\":{},\
             \"h\":{},\"l\":{},\"ix\":{},\"iy\":{},\"af_\":{},\"bc_\":{},\"de_\":{},\
             \"hl_\":{},\"iff1\":{},\"iff2\":{},\"i\":{},\"ram\":[{}]}}",
            after.pc,
            after.sp,
            after.a,
            after.f,
            after.b,
            after.c,
            after.d,
            after.e,
            after.h,
            after.l,
            after.ix,
            after.iy,
            af_,
            bc_,
            de_,
            hl_,
            cpu.int_enabled() as u8,
            cpu.iff2() as u8,
            cpu.i(),
            ram_s.join(",")
        )
        .ok();
    }
}
