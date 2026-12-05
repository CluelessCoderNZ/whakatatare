use crate::problem::Problem;
use app_state::AppState;
use crossterm::event::Event;
use message::AppMessage;
use ratatui::DefaultTerminal;
use ratatui::prelude::Widget;
use std::fmt::{Debug, Display};
use std::time::Duration;

mod message;
mod app_element;
mod util_display;
mod app_state;
mod main_view;


pub struct Application<
    'a,
    Input: Sync + Send,
    Output: PartialEq + Debug + Clone + Sync + Send,
    ExampleInput: Sync + Send
> {
    state: AppState<'a, Input, Output, ExampleInput>,
}

impl<'a, Input, Output, ExampleInput> Application<'a, Input, Output, ExampleInput>
where
    Input: Clone + TryFrom<ExampleInput> + Debug + Sync + Send + 'static,
    ExampleInput: Clone + Display + Sync + Send,
    Output: Clone + PartialEq + Debug  + Sync + Send + 'static
{

    pub fn start(problem: &'a Problem<Input, Output, ExampleInput>) -> anyhow::Result<()> {
        let mut app = Self {
            state: AppState::new(problem)
        };

        ratatui::run(|terminal| app.main_loop(terminal))?;
        Ok(())
    }

    fn main_loop(&mut self, terminal: &mut DefaultTerminal) -> anyhow::Result<()> {
        while self.state.running() {
            terminal.draw(|frame| self.state.render(frame))?;

            for message in self.check_input()? {
                self.process_message(message);
            }
            self.state.poll();
        }

        Ok(())
    }

    fn process_message(&mut self, message: AppMessage) {
        let mut next_message = Some(message);
        while let Some (message) = next_message.take() {
            (self.state, next_message) = self.state.clone().update(message);
        }
    }

    fn check_input(&self) -> anyhow::Result<Vec<AppMessage>> {
        if !crossterm::event::poll(Duration::from_millis(50))? {
            return Ok(vec![]);
        }

        let event = crossterm::event::read()?;
        let messages = match event {
            Event::Key(key_event) => AppMessage::from_key(key_event).collect(),
            _ => vec![]
        };

        Ok(messages)
    }
}