use crate::Msg;
use iced::{Task, futures::channel::mpsc};

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub enum Event {
    Ready,
    Lost,
    Show,
    Quit,
    Bypass,
    Toggle,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct State {
    pub es: bool,
    pub active: bool,
    pub bypass: bool,
}
pub type Updates = mpsc::UnboundedSender<State>;
pub fn start(_: State) -> (Updates, Task<Msg>) {
    let (tx, _) = mpsc::unbounded();
    (tx, Task::none())
}
