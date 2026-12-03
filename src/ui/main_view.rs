use std::fmt::{Display, Formatter};
use strum::EnumIter;

#[derive(Copy, Clone, PartialEq, EnumIter)]
pub enum MainViewTab {
    InputView,
    ParserView,
    RunnerView
}

impl Display for MainViewTab {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match &self {
            MainViewTab::InputView => write!(f, "Input"),
            MainViewTab::ParserView => write!(f, "Parser"),
            MainViewTab::RunnerView => write!(f, "Run"),
        }
    }
}