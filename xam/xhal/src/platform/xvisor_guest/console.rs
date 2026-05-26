/// Strong override of xlib's weak `_putch`. Routes the byte through SBI
/// legacy `console_putchar` (EID `0x01`); xvisor's SBI dispatcher forwards
/// to the host SBI which writes the host UART.
///
/// The `c as u8 as usize` double cast is deliberate: `i8` → `usize` would
/// sign-extend a non-ASCII byte (e.g. `0x80` would become
/// `0xFFFF_FFFF_FFFF_FF80`). The intermediate `u8` clears the high bits.
///
/// Legacy putchar (EID `0x01`) is deprecated upstream in favor of DBCN
/// (`console_write_byte`), but xkernels' historical SBI surface uses the
/// legacy ABI and xvisor's SBI dispatcher only services the legacy EID
/// this iteration.
#[allow(deprecated)]
#[unsafe(no_mangle)]
pub extern "C" fn _putch(c: i8) {
    sbi_rt::legacy::console_putchar(c as u8 as usize);
}
