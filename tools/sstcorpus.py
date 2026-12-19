#!/usr/bin/env python3
"""sstcorpus.py — mine the loop's sst corpus JSON against a final-state rule.

The job the suite-fix sessions kept hand-running `python3 -` for: read the
corpus at ~/.cache/openloop/sst/z80/<op>.json (written by
`openloop sst`), and for `--rule NAME` check every case's golden `final`
against a small built-in final-state rule model, printing the violation
count and the first violating case's fields. With `--adapter BIN`, also run
the sst_adapter per case and print golden-vs-actual first-diff fields —
the job `openloop sst` does only for the first failure. The suite verdict
itself stays the loop's `openloop sst --op NAME --all`.

Rules (initial -> expected final; every field outside the rule's writes is
untouched):
  retn  ED 45/4D/55/5D/65/6D/75/7D family — pc <- [sp] little-endian,
        sp += 2, iff1 <- iff2.

Compared fields are the real machine's: registers (a f b c d e h l ix iy,
the shadow set af_ bc_ de_ hl_), pc sp iff1 iff2 im, and the case's ram
bytes. Generator-state keys (i r ei p q wz) are excluded: r/wz/q/p are the
generator's own counters and quirk flags, not the instruction's effect.
(The corpus's ram list is sorted by ADDRESS, not [stack, code] — look stack
bytes up by sp address.)

Usage:
  python3 tools/sstcorpus.py "ed 55" --rule retn
  python3 tools/sstcorpus.py "ed 55" --adapter ./target/release/examples/sst_adapter
  [--corpus-dir DIR]  (default ~/.cache/openloop/sst/z80)
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

CORPUS_DIR_DEFAULT = Path.home() / ".cache/openloop/sst/z80"

# Fields compared golden-vs-rule / golden-vs-actual (real-machine state).
COMPARE_KEYS = ("pc", "sp", "a", "f", "b", "c", "d", "e", "h", "l",
                "ix", "iy", "iff1", "iff2", "im",
                "af_", "bc_", "de_", "hl_")


def load_corpus(op: str, corpus_dir: Path):
    path = corpus_dir / f"{op}.json"
    if not path.is_file():
        sys.exit(f"sstcorpus: no corpus at {path} (run `openloop sst` once "
                 f"for --op {op!r} to cache it)")
    with path.open() as fh:
        return path, json.load(fh)


def _mem(init):
    return {addr: val for addr, val in init.get("ram", [])}


def rule_retn(init, mem):
    """RETN family: pop PC little-endian from [sp], sp += 2, iff1 <- iff2."""
    sp = init["sp"]
    lo = mem.get(sp)
    hi = mem.get((sp + 1) & 0xFFFF)
    if lo is None or hi is None:
        return None  # the case's ram does not cover the stack top
    return {"pc": lo | (hi << 8), "sp": (sp + 2) & 0xFFFF,
            "iff1": init.get("iff2", 0)}


RULES = {"retn": rule_retn}


def expected_final(rule_name, init):
    mem = _mem(init)
    delta = RULES[rule_name](init, mem)
    if delta is None:
        return None
    final = {k: init[k] for k in COMPARE_KEYS if k in init}
    final.update(delta)
    final["ram"] = dict(mem)
    return final


def _ram_dict(ram):
    """The corpus's ram is a [[addr,val],..] list; expected is a dict."""
    return ram if isinstance(ram, dict) else dict(ram or [])


def diff_fields(exp, got):
    """Fields where exp and got differ (registers + ram bytes)."""
    diffs = {}
    for k in COMPARE_KEYS:
        if k in exp and k in got and exp[k] != got[k]:
            diffs[k] = (exp[k], got[k])
    exp_ram, got_ram = _ram_dict(exp.get("ram")), _ram_dict(got.get("ram"))
    for addr in sorted(set(exp_ram) | set(got_ram)):
        if exp_ram.get(addr) != got_ram.get(addr):
            diffs[f"ram[0x{addr:04X}]"] = (exp_ram.get(addr),
                                           got_ram.get(addr))
    return diffs


def rule_violations(cases, rule_name):
    """([(case name, diff dict)], skipped): every case the rule's final
    disagrees, plus the cases whose ram does not cover what the rule reads
    (the rule cannot judge them — never counted as agreement)."""
    out, skipped = [], 0
    for case in cases:
        exp = expected_final(rule_name, case["initial"])
        if exp is None:
            skipped += 1
            continue
        d = diff_fields(exp, case["final"])
        if d:
            out.append((case.get("name", "?"), d))
    return out, skipped


def adapter_violations(cases, adapter_bin, limit=None):
    """Run the adapter per case; [(name, diff dict)] golden-vs-actual."""
    out = []
    proc = subprocess.Popen([str(adapter_bin)], stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, text=True)
    try:
        for case in cases:
            if limit is not None and len(out) >= limit:
                break
            payload = json.dumps(case)  # the adapter reads the whole case
            proc.stdin.write(payload + "\n")
            proc.stdin.flush()
            line = proc.stdout.readline()
            if not line:
                sys.exit("sstcorpus: adapter died (no answer line)")
            actual = json.loads(line)
            golden = dict(case["final"])
            golden["ram"] = dict(golden.get("ram", []))
            d = {}
            for k in COMPARE_KEYS:
                if k in actual and k in golden and actual[k] != golden[k]:
                    d[k] = (golden[k], actual[k])
            a_ram = dict(actual.get("ram", []))
            g_ram = golden.get("ram", {})
            for addr in sorted(set(a_ram) | set(g_ram)):
                if a_ram.get(addr) != g_ram.get(addr):
                    d[f"ram[0x{addr:04X}]"] = (g_ram.get(addr),
                                               a_ram.get(addr))
            if d:
                out.append((case.get("name", "?"), d))
    finally:
        proc.stdin.close()
        proc.wait()
    return out


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("op", help="corpus op name, e.g. 'ed 55' or '37'")
    ap.add_argument("--rule", help="built-in final-state rule name "
                                   f"({', '.join(sorted(RULES))})")
    ap.add_argument("--adapter", metavar="BIN",
                    help="run this adapter per case, golden-vs-actual")
    ap.add_argument("--corpus-dir", type=Path, default=CORPUS_DIR_DEFAULT)
    ap.add_argument("--show", type=int, default=5,
                    help="max violating cases to detail (default 5)")
    args = ap.parse_args(argv)
    if not args.rule and not args.adapter:
        ap.error("need --rule NAME and/or --adapter BIN")

    path, cases = load_corpus(args.op, args.corpus_dir)
    print(f"corpus: {path}  cases: {len(cases)}")
    rc = 0
    if args.rule:
        if args.rule not in RULES:
            sys.exit(f"sstcorpus: unknown rule {args.rule!r} "
                     f"(known: {', '.join(sorted(RULES))})")
        viol, skipped = rule_violations(cases, args.rule)
        print(f"rule: {args.rule}  {len(viol)} violations"
              + (f"  ({skipped} cases skipped: rule cannot read their ram)"
                 if skipped else ""))
        for name, d in viol[:args.show]:
            fields = ", ".join(f"{k}: rule=0x{v[0]:X} golden=0x{v[1]:X}"
                               if isinstance(v[0], int) and v[0] <= 0xFFFF
                               else f"{k}: rule={v[0]} golden={v[1]}"
                               for k, v in d.items())
            print(f"  {name}: {fields}")
        if viol:
            rc = 1
    if args.adapter:
        viol = adapter_violations(cases, args.adapter)
        print(f"adapter: {len(viol)}/{len(cases)} mismatches")
        for name, d in viol[:args.show]:
            fields = ", ".join(f"{k}: golden=0x{v[0]:X} actual=0x{v[1]:X}"
                               if isinstance(v[0], int) and v[0] <= 0xFFFF
                               else f"{k}: golden={v[0]} actual={v[1]}"
                               for k, v in d.items())
            print(f"  {name}: {fields}")
        if viol:
            rc = 1
    return rc


if __name__ == "__main__":
    sys.exit(main())