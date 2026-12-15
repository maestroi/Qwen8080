//! M5a-6: the HI-TECH compile chain — a transient's warm boot must return to
//! $EXEC (the indirect command processor), not reload the system out from
//! under it.
//!
//! $EXEC self-relocates to the top of memory (just below the BDOS entry at
//! EC06h), puts its 3-byte BDOS trampoline at `cmdstart-3` (E8DCh), points the
//! BDOS vector (word@6) at that trampoline, and hooks WBOOT+1 (0001h) to its
//! `loop` so every child transient's `jp 0` lands back on the next command in
//! the indirect file. The child's stack is based at word@6 (the CRT does
//! `ld hl,(6); ld sp,hl`) and grows down through the CCP — sacrificial during
//! the chain.
//!
//! The emulator's warm-boot reload (`restore_system` at pc==0, since the HD
//! has no system tracks) fired unconditionally: it wiped $EXEC's relocated
//! image and trampoline along with the rest of E400h..FFFFh, so the next BDOS
//! call landed in restored CCP code instead of EC06. That is the 2026-12-15
//! M5a runaway — CPP's stack clobbered the CCP's `printbc` at E492, and the
//! "BDOS" call through the stale word@6=E8DC executed the restored CCP bytes.
//! The reload must be skipped when the WBOOT vector is hooked (target !=
//! FA00h): that is a child exit returning to $EXEC, not a genuine reload.

use i8080_cli::boot::BootMachine;
use i8080_cli::mkdisk;
use i8080_core::{Bus, CpuKind};
use std::path::PathBuf;

/// A transient that hooks WBOOT+1 to its `loop` (as $EXEC does), plants a
/// sentinel in the OS region, then warm-boots (`jp 0`). If the warm-boot
/// reload fires anyway the sentinel is replaced by the original system bytes;
/// skipped correctly (hooked vector) the sentinel survives and the jump lands
/// on `loop`.
///
///   0100: 31 00 02   lxi sp,0200h   ; scratch stack, clear of the code
///   0103: 21 13 01   lxi h,0113h    ; loop address
///   0106: 22 01 00   shld 0001h     ; hook WBOOT+1 -> 0113
///   0109: 21 EF BE   lxi h,0BEEFh   ; sentinel (low byte EF at E8DF)
///   010C: 22 DF E8   shld 0E8DFh    ; plant it in the OS region
///   010F: C3 00 00   jmp 0000h      ; warm boot
///   0112: 76         hlt            ; unreachable
///   0113: C3 13 01   loop: jmp 0113h; stay put
const PROG: &[u8] = &[
    0x31, 0x00, 0x02, 0x21, 0x13, 0x01, 0x22, 0x01, 0x00, 0x21, 0xEF, 0xBE, 0x22, 0xDF, 0xE8, 0xC3,
    0x00, 0x00, 0x76, 0xC3, 0x13, 0x01,
];

fn tmp_img(tag: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!("i8080-m5a6-{tag}-{}", std::process::id()));
    std::fs::write(&path, mkdisk::build_hd_image()).expect("write hd image");
    path
}

#[test]
fn wboot_hook_survives_warm_boot_reload() {
    let img = tmp_img("hook");
    let mut m = BootMachine::new_with_kind(&img, None, CpuKind::Z80).expect("boot");
    m.load_com(PROG).expect("load");
    m.enter_program(); // pc = 0100
    for _ in 0..64 {
        m.step().expect("step");
        if m.cpu.pc() == 0x0113 {
            break;
        }
    }
    assert_eq!(m.cpu.pc(), 0x0113, "the hooked WBOOT must jump to loop");
    assert_eq!(
        m.bus.read(0xE8DF),
        0xEF,
        "a hooked WBOOT (a child exit returning to $EXEC) must not trigger the \
         warm-boot system reload — it wiped $EXEC's relocated image and trampoline"
    );
    std::fs::remove_file(&img).ok();
}
