pub const PORT: &str = "37564";

pub enum Message {
    Exit,
    UpdateButtonState(u16),
    Pass,
}
