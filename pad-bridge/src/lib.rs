pub mod report;

#[used]
#[no_mangle]
pub static VILAUNCHER_PAD_BRIDGE: [u8; 24] = *b"VILAUNCHER-PAD-BRIDGE/1\0";

#[cfg(windows)]
mod bridge;
