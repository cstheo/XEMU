use xconfig::TASK_STACK_SIZE;

/// Boot-time stack reservation in `.bss.stack`.
#[unsafe(link_section = ".bss.stack")]
static mut STACK: [u8; TASK_STACK_SIZE] = [0; TASK_STACK_SIZE];

// `sstatus.FS` bits [14:13] gate the F/D unit. xvisor enters the guest with
// `vsstatus = 0` (FS = Off), and any FP op in the guest would raise an
// illegal-instruction trap. Initialise `sstatus.FS = Initial` here so the
// guest is FP-ready the moment `main` runs. xvisor's VM-entry recipe zeros
// `vsstatus`, but FS gating in V=1 mode is governed by `sstatus.FS` (the V=1
// alias of the host-side bits), so setting it here is what the guest sees.
const SSTATUS_FS_INITIAL: usize = 1 << 13;

/// VS-mode entry point installed at the binary's link base
/// (`kernel-base = 0x80200000`). xvisor's `sret` lands here with `a0 = 0`
/// (hartid) and `a1 = 0` (no DTB this iteration); the guest is otherwise
/// responsible for its own setup.
#[unsafe(naked)]
#[unsafe(no_mangle)]
#[unsafe(link_section = ".text.boot")]
pub unsafe extern "C" fn _start() -> ! {
    core::arch::naked_asm!(
        "
            li      t0, {fs_initial}
            csrs    sstatus, t0

            la      sp, {stack}
            li      t0, {stack_size}
            add     sp, sp, t0

            call    {_trm_init}
        ",
        fs_initial = const SSTATUS_FS_INITIAL,
        stack_size = const TASK_STACK_SIZE,
        stack = sym STACK,
        _trm_init = sym super::_trm_init,
    );
}
