pub const PORT: &str = "37564";

pub enum Packet {
    Exit,
    UpdateButtonState(u16),
    /// Bool is whether stick is left
    UpdateStickState(bool, i16, i16),
    /// Bool is whether trigger is left
    UpdateTriggerState(bool, u8),
    Heartbeat,
    /// Only used internally by the steamdeck frontend
    CloseFrontend,
}
pub struct SharedButtons {}

// from the vigem_client source code.
// put here so the type can be used without the entire dependency
impl SharedButtons {
    /// Dpad up button.
    pub const UP: u16 = 0x0001;
    /// Dpad down button.
    pub const DOWN: u16 = 0x0002;
    /// Dpad left button.
    pub const LEFT: u16 = 0x0004;
    /// Dpad right button.
    pub const RIGHT: u16 = 0x0008;
    /// Start button.
    pub const START: u16 = 0x0010;
    /// Back button.
    pub const BACK: u16 = 0x0020;
    /// Left thumb button.
    pub const LTHUMB: u16 = 0x0040;
    /// Right thumb button.
    pub const RTHUMB: u16 = 0x0080;
    /// Left shoulder button.
    pub const LB: u16 = 0x0100;
    /// Right shoulder button.
    pub const RB: u16 = 0x0200;
    /// Xbox guide button.
    pub const GUIDE: u16 = 0x0400;
    /// A button.
    pub const A: u16 = 0x1000;
    /// B button.
    pub const B: u16 = 0x2000;
    /// X button.
    pub const X: u16 = 0x4000;
    /// Y button.
    pub const Y: u16 = 0x8000;
}
