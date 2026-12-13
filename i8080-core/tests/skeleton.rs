//! M1 skeleton tests: the workspace's public API exists and starts clean.
//! Execution behaviour (step, BDOS) is tested in M2.

use i8080_core::{CpmBus, Cpu};

#[test]
fn cpu_starts_at_power_on_state() {
    let cpu = Cpu::new();
    assert_eq!(cpu.pc(), 0x0000);
    assert_eq!(cpu.sp(), 0x0000);
    assert_eq!(cpu.a(), 0);
    assert_eq!(cpu.b(), 0);
    assert_eq!(cpu.c(), 0);
    assert_eq!(cpu.d(), 0);
    assert_eq!(cpu.e(), 0);
    assert_eq!(cpu.h(), 0);
    assert_eq!(cpu.l(), 0);
}

#[test]
fn reset_returns_cpu_to_power_on_state() {
    let mut cpu = Cpu::new();
    cpu.reset();
    assert_eq!(cpu.pc(), 0x0000);
    assert_eq!(cpu.sp(), 0x0000);
    assert_eq!(cpu.a(), 0);
}

#[test]
fn cpm_bus_starts_empty_and_not_halted() {
    let bus = CpmBus::default();
    assert!(bus.out.is_empty());
    assert!(!bus.halted);
}
