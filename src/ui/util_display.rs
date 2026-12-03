use crate::problem::{Example, NamedExample, RunResult};
use ratatui::prelude::{Line, Span, Style};
use ratatui::widgets::ListItem;
use std::fmt::Debug;

impl<'a, In: Debug, Out: Debug> Into<ListItem<'a>> for &NamedExample<In, Out> {
    fn into(self) -> ListItem<'a> {
        match &self.example {
            Example::Unknown { .. }
                => ListItem::new(format!("{}", self.name)),
            Example::Known { expected, .. }
                => ListItem::new(format!("{} [{:?}]", self.name, expected))
        }
    }
}

impl<'a, T: Debug + PartialEq> Into<Line<'a>> for &'a RunResult<T> {
    fn into(self) -> Line<'a> {
        match &self.expected {
            Some(expected) => {
                let result_style = match *expected == self.result {
                    true => Style::default().green(),
                    false => Style::default().red(),
                };

                Line::from(vec![
                    Span::styled("Result: ", Style::default().white()),
                    Span::styled(format!("{:?}", self.result), result_style),
                    Span::styled(format!(" [{:?}]", expected), result_style),
                    Span::styled(" in ", Style::default().white()),
                    Span::styled(format!("{:.3?}", self.duration), Style::default().light_blue())
                ])
            },
            None => {
                Line::from(vec![
                    Span::styled("Result: ", Style::default().white()),
                    Span::styled(format!("{:?}", self.result), Style::default().green()),
                    Span::styled(" in ", Style::default().white()),
                    Span::styled(format!("{:.3?}", self.duration), Style::default().light_blue())
                ])
            }
        }
    }
}