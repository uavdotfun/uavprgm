//! Compile-time stripped logs — enable with `cargo build --features logs`.
#[macro_export]
macro_rules! uav_msg {
    ($($arg:tt)*) => {
        #[cfg(feature = "logs")]
        ::anchor_lang::solana_program::log::uav_msg!($($arg)*);
    };
}
