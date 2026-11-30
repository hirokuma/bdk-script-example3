//! P2TR/P2WSH HTLC construction.

/// Number of blocks until a refund becomes valid.
pub const HTLC_REFUND_BLOCKS: u32 = 16;

/// Maximum number of blocks to monitor for a funded HTLC.
pub const HTLC_MONITOR_BLOCKS: u32 = 32;

/// HTLC address style.
#[derive(Debug, Clone, Copy)]
pub enum AddressType {
    /// Pay-to-Witness-Script-Hash.
    P2wsh,
    /// Pay-to-Taproot.
    P2tr,
}
