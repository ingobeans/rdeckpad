pub const PORT: &str = "37564";

#[expect(dead_code)]
pub enum Message {
    Exit,
    UpdateButtonState(u16),
    /// Bool is whether stick is left
    UpdateStickState(bool, i16, i16),
    /// Bool is whether trigger is left
    UpdateTriggerState(bool, u8),
    Pass,
}
