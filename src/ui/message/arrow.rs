use ratatui::widgets::ScrollbarState;
use crate::ui::app_element::AppElement;
use crate::ui::message::select::SelectMessage;
use strum::EnumIter;

#[derive(Copy, Clone, PartialEq, EnumIter)]
pub enum ArrowMessage {
    Up,
    Down,
    Left,
    Right
}

impl ArrowMessage {
    pub(crate) fn select_message<T: PartialEq + Clone>(&self) -> SelectMessage<T> {
        match self {
            ArrowMessage::Down | ArrowMessage::Right => SelectMessage::Next,
            ArrowMessage::Up | ArrowMessage::Left => SelectMessage::Previous
        }
    }

    pub(crate) fn scroll(&self, scroll: &mut (ScrollbarState, ScrollbarState)) {
        match self {
            ArrowMessage::Up => scroll.0.prev(),
            ArrowMessage::Down => scroll.0.next(),
            ArrowMessage::Left => scroll.1.prev(),
            ArrowMessage::Right => scroll.1.next(),
        }
    }

    pub(crate) fn vertical(&self) -> bool {
        match self {
            ArrowMessage::Up | ArrowMessage::Down => true,
            ArrowMessage::Left | ArrowMessage::Right => false,
        }
    }

    pub(crate) fn horizontal(&self) -> bool {
        match self {
            ArrowMessage::Left | ArrowMessage::Right => true,
            ArrowMessage::Up | ArrowMessage::Down => false,
        }
    }

    pub(crate) fn next_element(&self, previous: Option<AppElement>, current: AppElement) -> Option<AppElement> {
        let neighbours = match &self {
            ArrowMessage::Up => current.above(),
            ArrowMessage::Down => current.below(),
            ArrowMessage::Left => current.left_of(),
            ArrowMessage::Right => current.right_of()
        };

        if previous.is_some_and(|previous| neighbours.contains(&previous)) {
            previous
        } else {
            neighbours.into_iter().next()
        }
    }
}