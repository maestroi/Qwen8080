use i8080_cli::boot::BootMachine;
use i8080_core::CpuKind;

#[test]
fn boot_bus_memory_access_is_direct_and_safe() {
    let mut m = BootMachine::new_mem(CpuKind::I8080).unwrap();
    m.bus.poke_memory(0x0300, &[1, 2, 3, 4]).unwrap();
    assert_eq!(m.bus.peek_memory(0x0300, 4).unwrap(), vec![1, 2, 3, 4]);
    assert!(m.bus.peek_memory(0xFFFF, 2).is_err());
    assert!(m.bus.poke_memory(0xFFFF, &[1, 2]).is_err());
    assert_eq!(m.bus.peek_memory(0x0300, 4).unwrap(), vec![1, 2, 3, 4]);
}

#[test]
fn com_program_prints_through_bdos_and_exits() {
    let src = "ORG 0100H\nMVI C,9\nLXI D,MSG\nCALL 5\nHLT\nMSG: DB 'HI$'\n";
    let code = i8080_asm::assemble(src, 0x100).unwrap();
    let mut m = BootMachine::new_mem(CpuKind::I8080).unwrap();
    m.bus.set_bdos_vector();
    m.init_bdos_disk().unwrap();
    m.load_com(&code).unwrap();
    m.enter_program();
    let mut out = Vec::new();
    for _ in 0..5000 {
        if m.cpu.halted() {
            break;
        }
        m.step().unwrap();
        out.extend(m.bus.take_output());
    }
    assert_eq!(out, b"HI", "pc={:04X}", m.cpu.pc());
    assert!(m.cpu.halted());
    assert_eq!(m.bus.peek_memory(0x0100, 1).unwrap(), vec![0x0E]);
}
