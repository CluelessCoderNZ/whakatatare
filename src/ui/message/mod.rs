use crate::history::{FieldHandle, HistoryLogConfig};
use crate::ui::app_element::AppElement;
use crate::ui::main_view::MainViewTab;
use arrow::ArrowMessage;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use select::SelectMessage;

pub mod arrow;
pub mod select;

pub enum AppMessage {
    Quit,
    FocusElement(SelectMessage<AppElement>),
    FocusTab(SelectMessage<MainViewTab>),
    SelectExample(SelectMessage<String>),
    SelectSolver(SelectMessage<String>),
    SelectHistoryField(SelectMessage<FieldHandle>),
    SelectHistoryFieldData(SelectMessage<usize>),
    Move(ArrowMessage),
    SuperMove(ArrowMessage),
    RunSolver(Option<HistoryLogConfig>),
    ConfirmAction
}

impl AppMessage {
    fn move_message(message: ArrowMessage, is_super: bool) -> Self {
        if is_super {
            Self::SuperMove(message)
        } else {
            Self::Move(message)
        }
    }
}

impl TryFrom<KeyEvent> for AppMessage {
    type Error = ();

    fn try_from(event: KeyEvent) -> Result<Self, Self::Error> {
        let shift_pressed = event.modifiers.contains(KeyModifiers::SHIFT);

        match event.code {
            KeyCode::Char('q') | KeyCode::Esc => Some(AppMessage::Quit),
            KeyCode::Tab => Some(AppMessage::FocusElement(SelectMessage::Next)),
            KeyCode::BackTab => Some(AppMessage::FocusElement(SelectMessage::Previous)),
            KeyCode::Up => Some(Self::move_message(ArrowMessage::Up, shift_pressed)),
            KeyCode::Down => Some(Self::move_message(ArrowMessage::Down, shift_pressed)),
            KeyCode::Left => Some(Self::move_message(ArrowMessage::Left, shift_pressed)),
            KeyCode::Right => Some(Self::move_message(ArrowMessage::Right, shift_pressed)),
            KeyCode::Enter => Some(AppMessage::ConfirmAction),
            _ => None
        }.ok_or(())
    }
}