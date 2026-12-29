//! Receive card messages. A phone sends files into the Lumen folder.

use crate::share::Event;

#[derive(Debug, Clone)]
pub enum ShareMsg {
    Open,
    Close,
    /// An event of the server started by the opening `seq`.
    Event(u64, Event),
}
