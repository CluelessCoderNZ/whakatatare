use crate::history::{FieldHandle, HistoryLogConfig};
use crate::ui::app_element::AppElement;
use crate::ui::main_view::MainViewTab;
use arrow::ArrowMessage;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use select::SelectMessage;

pub mod arrow;
pub mod select;

#[derive(Clone)]
pub enum AppMessage {
    Quit,
    FocusElement(SelectMessage<AppElement>),
    FocusTab(SelectMessage<MainViewTab>),
    SelectExample(SelectMessage<String>),
    SelectSolver(SelectMessage<String>),
    SelectHistoryField(SelectMessage<FieldHandle>),
    SelectHistoryFieldData(SelectMessage<usize>),
    ScrollInput(ArrowMessage),
    ScrollParser(ArrowMessage),
    Move(ArrowMessage),
    SuperMove(ArrowMessage),
    RunSolver(Option<HistoryLogConfig>),
    ConfirmAction
}

impl AppMessage {
    fn move_message(message: ArrowMessage, shift: bool, ctrl: bool) -> (Self, usize) {
        match (shift, ctrl) {
            (true, false) => (AppMessage::SuperMove(message), 1),
            (false, false) => (AppMessage::Move(message), 1),
            (false, true) => (AppMessage::Move(message), 10),
            (true, true) => (AppMessage::Move(message), 100)
        }
    }

    pub fn from_key(event: KeyEvent) -> impl Iterator<Item = Self> {
        let shift_pressed = event.modifiers.contains(KeyModifiers::SHIFT);
        let ctrl_pressed = event.modifiers.contains(KeyModifiers::CONTROL);

        match event.code {
            KeyCode::Char('q') | KeyCode::Esc => Some((AppMessage::Quit, 1)),
            KeyCode::Tab => Some((AppMessage::FocusElement(SelectMessage::Next), 1)),
            KeyCode::BackTab => Some((AppMessage::FocusElement(SelectMessage::Previous), 1)),
            KeyCode::Up => Some(Self::move_message(ArrowMessage::Up, shift_pressed, ctrl_pressed)),
            KeyCode::Down => Some(Self::move_message(ArrowMessage::Down, shift_pressed, ctrl_pressed)),
            KeyCode::Left => Some(Self::move_message(ArrowMessage::Left, shift_pressed, ctrl_pressed)),
            KeyCode::Right => Some(Self::move_message(ArrowMessage::Right, shift_pressed, ctrl_pressed)),
            KeyCode::Enter => Some((AppMessage::ConfirmAction, 1)),
            _ => None
        }.map(|(message, count)| std::iter::repeat_n(message, count))
            .into_iter().flatten()
    }
}