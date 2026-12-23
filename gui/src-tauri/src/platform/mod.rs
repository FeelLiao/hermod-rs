pub mod colors;
#[cfg(windows)]
#[allow(unsafe_code)]
pub mod windows;

pub use colors::ColorTokens;
#[cfg(desktop)]
pub use colors::refresh_and_emit;
