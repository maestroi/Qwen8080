//! T5 (fix): `i8080 cpm --cpu z80` must run a Z80 CP/M program whose
//! startup gates on BDOS fn 12 (version) — the HI-TECH C CRTCPM pattern
//! (ZCRTCPM.AS `memok:` does `ld c,12 / call 5`, then reads H/L to tell
//! MP/M from CP/M 3 from CP/M 2.2) — and print through fn 6 (direct
//! console output, CPMDCIO in the library's GETCH.C/WRITE.C). Before the
//! fix the minimal BDOS ignored both: fn 12 left stale H/L so the program
//! took the wrong version branch, and fn 6 dropped the character, so the
//! run printed nothing and the CLI noted "ran but produced no console
//! output" — while the same COM prints `hello, world` under
//! `boot --cpu z80` (GOAL outcome 5, sw05's reference verdict).
//!
//! The first test reproduces the startup gate: a Z80-only CPU check
//! (`SUB A` overflows never -> P/V=0 -> JPO taken; on the 8080 even
//! parity sets P/V=1), then fn 12 with a garbage HL the call must
//! overwrite, then the H==0 / L<30h CP/M 2.2 branch printing `CPM22`
//! via fn 6. Old code prints `BAD` (stale H!=0); new code prints `CPM22`.
//! The second test pins fn 32 (get user number, E=0FFh -> A): the exit
//! path of a real HI-TECH COM — without it the run never ends.

use std::process::Command;

const GATE_SRC: &str = "\
BDOS    EQU 5
        ORG 0100H
        SUB A           ; Z80: no overflow -> P/V=0; 8080: even -> P/V=1
        JPO Z80PATH
        LXI D,MSG8080
        MVI C,9
        CALL BDOS
        MVI C,0
        CALL BDOS
Z80PATH LXI H,0BEEFH    ; garbage a working fn 12 must overwrite
        MVI C,12        ; BDOS fn 12: version
        CALL BDOS
        MOV A,H
        ORA A
        JZ CHKLMV       ; H==0: not MP/M
        JMP BAD
CHKLMV  MOV A,L
        CPI 30H
        JC PRINTOK      ; L<30h: CP/M 2.2 (version 22h)
BAD     LXI D,MSGBAD
        MVI C,9
        CALL BDOS
        JMP DONE
PRINTOK MVI E,'C'       ; fn 6: direct console output, one char each
        MVI C,6
        CALL BDOS
        MVI E,'P'
        MVI C,6
        CALL BDOS
        MVI E,'M'
        MVI C,6
        CALL BDOS
        MVI E,'2'
        MVI C,6
        CALL BDOS
        MVI E,'2'
        MVI C,6
        CALL BDOS
DONE    MVI C,0
        CALL BDOS
MSG8080 DB 'NOZ80',13,10,'$'
MSGBAD  DB 'BAD',13,10,'$'
        END
";

const USERNUM_SRC: &str = "\
BDOS    EQU 5
        ORG 0100H
        MVI A,0EEH      ; garbage A the call must overwrite
        MVI C,32        ; BDOS fn 32: get user number (E=0FFh -> A)
        MVI E,0FFH
        CALL BDOS
        ADI 41H         ; 'A' + A: user 0 (CP/M 2.2 boot default) -> 'A'
        MOV E,A
        MVI C,2
        CALL BDOS
        MVI C,0
        CALL BDOS
        END
";

fn run_cpm_z80(tag: &str, src: &str) -> (bool, String, String) {
    let code = i8080_asm::assemble(src, 0x0100).expect("assemble T5 COM");
    if std::env::var("T5_DUMP").is_ok() {
        eprintln!("bytes: {:02X?}", &code[..code.len().min(48)]);
    }
    let dir = std::env::temp_dir().join(format!("i8080-t5-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("T5PROG.COM");
    std::fs::write(&path, &code).expect("write temp .COM");
    let out = Command::new(env!("CARGO_BIN_EXE_i8080"))
        .args(["cpm", "--cpu", "z80"])
        .arg(&path)
        .output()
        .expect("run i8080 cpm --cpu z80");
    std::fs::remove_dir_all(&dir).ok();
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn cpm_z80_runs_version_gated_program() {
    let (ok, stdout, stderr) = run_cpm_z80("gate", GATE_SRC);
    assert!(ok, "exit 0; stderr: {stderr}");
    assert!(
        stdout.contains("CPM22"),
        "fn 12 (version) + fn 6 (direct console output) must reach the \
         console; stdout {stdout:?}, stderr {stderr:?}"
    );
    assert!(
        !stderr.contains("no console output"),
        "the run must not be silent; stderr {stderr:?}"
    );
}

#[test]
fn cpm_z80_bdos_returns_user_number() {
    let (ok, stdout, stderr) = run_cpm_z80("usrnum", USERNUM_SRC);
    assert!(ok, "exit 0; stderr: {stderr}");
    assert_eq!(
        stdout.trim(),
        "A",
        "fn 32 with E=0FFh returns the user number (0 at CP/M 2.2 boot) \
         in A; stdout {stdout:?}, stderr {stderr:?}"
    );
}
