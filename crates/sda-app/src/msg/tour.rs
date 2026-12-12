//! Tour messages. The tour card sends them.

#[derive(Debug, Clone)]
pub enum TourMsg {
    Open,
    Next,
    Back,
    Close,
}
