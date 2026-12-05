use crate::history::{FieldHandle, HistoryLogConfig};
use crate::problem::{Problem, RunResult};
use crate::ui::app_element::AppElement;
use crate::ui::main_view::MainViewTab;
use crate::ui::message::AppMessage;
use crate::ui::message::select::SelectMessage;
use ratatui::widgets::{ListState, ScrollbarState};
use runner::RunnerState;
use std::fmt::{Debug, Display};
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::Instant;
use strum::IntoEnumIterator;
use crate::ui::app_state::render::DiffStrategy;

pub(crate) mod runner;
mod render;

#[derive(Clone)]
pub struct AppState<
    'a,
    Input: Sync + Send,
    Output: PartialEq + Debug + Clone + Sync + Send,
    ExampleInput: Sync + Send
> {
    problem: &'a Problem<Input, Output, ExampleInput>,

    runner: RunnerState<Output>,
    history_capture_count: usize,

    is_running: bool,
    prev_focused_element: Option<AppElement>,
    focused_element: AppElement,

    active_tab: MainViewTab,

    list_state_example: ListState,
    list_state_solver: ListState,
    list_state_history_field: ListState,
    list_state_history_data: ListState,

    scroll_input: (ScrollbarState, ScrollbarState),
    scroll_parser: (ScrollbarState, ScrollbarState),
    scroll_canvas: (ScrollbarState, ScrollbarState),

    diff_visual: DiffStrategy
}

impl<'a, Input, Output, ExampleInput> AppState<'a, Input, Output, ExampleInput>
where
    Input: Clone + TryFrom<ExampleInput> + Debug + Sync + Send + 'static,
    ExampleInput: Clone + Display + Sync + Send,
    Output: Clone + PartialEq + Debug + Sync + Send + 'static
{
    pub(crate) fn new(problem: &'a Problem<Input, Output, ExampleInput>) -> Self {
        Self {
            problem,
            runner: RunnerState::Inactive,
            history_capture_count: 1000,
            is_running: true,
            prev_focused_element: None,
            focused_element: AppElement::MainView,
            active_tab: MainViewTab::RunnerView,
            list_state_example: ListState::default().with_selected(Some(0)),
            list_state_solver: ListState::default().with_selected(Some(0)),
            list_state_history_field: ListState::default(),
            list_state_history_data: ListState::default(),
            scroll_input: (ScrollbarState::default(), ScrollbarState::default()),
            scroll_parser: (ScrollbarState::default(), ScrollbarState::default()),
            scroll_canvas: (ScrollbarState::default(), ScrollbarState::default()),
            diff_visual: DiffStrategy::ShowPast(1)
        }
    }

    pub fn running(&self) -> bool {
        self.is_running
    }

    pub fn selected_history_field(&self) -> Option<FieldHandle> {
        let log = self.runner.run_history()?;

        log.get_unique_fields()
            .nth(self.list_state_history_field.selected().unwrap_or_default())
            .map(|field| FieldHandle::from(field))
    }

    pub fn selected_history_data_count(&self) -> Option<usize> {
        self.runner.run_history()?
            .get_value_record_count(&self.selected_history_field()?)
    }

    pub fn poll(&mut self) {
        if let RunnerState::Running(_, handle) = self.runner.clone() {
            if handle.is_finished() {
                self.runner = RunnerState::Inactive;
                let handle = Rc::into_inner(handle).unwrap();
                let output = handle.join().unwrap();
                self.list_state_history_field.select(Some(0));
                self.list_state_history_data.select(Some(0));
                self.runner = RunnerState::Finished(Rc::new(output));
            }
        }
    }

    pub fn update(self, message: AppMessage) -> (Self, Option<AppMessage>) {
        match message {
            AppMessage::Quit => {
                (Self {
                    is_running: false,
                    .. self
                }, None)
            },
            AppMessage::FocusElement(select_message) => {
                (Self {
                    prev_focused_element: Some(self.focused_element),
                    focused_element: select_message.select(
                        Some(self.focused_element),
                        AppElement::iter()
                    ).unwrap(),
                    .. self
                }, None)
            },
            AppMessage::FocusTab(select_message) => {
                (Self {
                    active_tab: select_message.select(
                        Some(self.active_tab),
                        MainViewTab::iter()
                    ).unwrap(),
                    .. self
                }, None)
            },
            AppMessage::SelectExample(select_message) => {
                (Self {
                    list_state_example: self.list_state_example.with_selected(
                        select_message.select_index(
                            self.list_state_example.selected(),
                            self.problem.get_examples().map(|example| &example.name)
                        )
                    ),
                    .. self
                }, None)
            },
            AppMessage::SelectSolver(select_message) => {
                (Self {
                    list_state_solver: self.list_state_solver.with_selected(
                        select_message.select_index(
                            self.list_state_solver.selected(),
                            self.problem.get_solution_names()
                        )
                    ),
                    .. self
                }, None)
            },
            AppMessage::SelectHistoryField(select_message) => {
                (Self {
                    list_state_history_field: self.list_state_history_field.with_selected(
                        select_message.select_index(
                            self.list_state_history_field.selected(),
                            self.runner.run_history()
                                .iter()
                                .flat_map(|history| history.get_unique_fields())
                                .map(|field| FieldHandle::from(field))
                        )
                    ),
                    .. self
                }, Some(
                    AppMessage::SelectHistoryFieldData(
                        SelectMessage::Item(self.list_state_history_data.selected().unwrap_or_default())
                    )
                ))
            },
            AppMessage::SelectHistoryFieldData(select_message) => {
                (Self {
                    list_state_history_data: self.list_state_history_data.with_selected(
                        select_message.select_index(
                            self.list_state_history_data.selected(),
                            self.selected_history_data_count()
                                .iter()
                                .flat_map(|count| 0..*count)
                        )
                    ),
                    .. self
                }, None)
            }
            AppMessage::RunSolver(config) => match self.create_runner(config) {
                Ok(handle) => (
                    Self {
                        runner: RunnerState::Running(Instant::now(), Rc::new(handle)),
                        active_tab: MainViewTab::RunnerView,
                        focused_element: AppElement::MainView,
                        prev_focused_element: Some(self.focused_element),
                        .. self
                    },
                    None
                ),
                Err(_) => (self, None)
            },
            AppMessage::ScrollInput(arrow_message) => {
                let mut new_scroll = self.scroll_input.clone();
                arrow_message.scroll(&mut new_scroll);

                (Self {
                    scroll_input: new_scroll,
                    ..self
                }, None)
            },
            AppMessage::ScrollParser(arrow_message) => {
                let mut new_scroll = self.scroll_parser.clone();
                arrow_message.scroll(&mut new_scroll);

                (Self {
                    scroll_parser: new_scroll,
                    ..self
                }, None)
            },
            AppMessage::Move(arrow_message) => {
                let response = match self.focused_element {
                    AppElement::ExampleCollection => Some(AppMessage::SelectExample(arrow_message.select_message())),
                    AppElement::SolverCollection => Some(AppMessage::SelectSolver(arrow_message.select_message())),
                    AppElement::MainTabSelector => Some(AppMessage::FocusTab(arrow_message.select_message())),
                    AppElement::MainView => match self.active_tab {
                        MainViewTab::InputView => Some(AppMessage::ScrollInput(arrow_message)),
                        MainViewTab::ParserView => Some(AppMessage::ScrollParser(arrow_message)),
                        MainViewTab::RunnerView => match arrow_message.horizontal() {
                            true => Some(AppMessage::SelectHistoryField(arrow_message.select_message())),
                            false => Some(AppMessage::SelectHistoryFieldData(arrow_message.select_message())),
                        }
                    }
                };

                (self, response)
            },
            AppMessage::SuperMove(arrow_message) => {
                let response = arrow_message
                    .next_element(self.prev_focused_element, self.focused_element)
                    .map(|element| AppMessage::FocusElement(SelectMessage::Item(element)));

                (self, response)
            },
            AppMessage::ConfirmAction => {
                let response = match (self.focused_element, self.active_tab) {
                    (AppElement::MainView, MainViewTab::RunnerView) |
                    (AppElement::MainTabSelector, MainViewTab::RunnerView)
                        => Some(AppMessage::RunSolver(Some(HistoryLogConfig::CaptureFirstN(self.history_capture_count)))),
                    _   => None
                };

                (self, response)
            }
        }
    }

    fn create_runner(&self, config: Option<HistoryLogConfig>) -> anyhow::Result<JoinHandle<RunResult<Output>>> {
        if let RunnerState::Running(_,_) = &self.runner {
            return Err(anyhow::anyhow!("Runner already active"));
        }

        let solution = self.list_state_solver.selected()
            .and_then(|index| self.problem.get_solution_names().nth(index));

        if solution.is_none() {
            return Err(anyhow::anyhow!("Solution not selected"));
        }

        let example = self.list_state_example.selected()
            .and_then(|index| self.problem.get_examples().nth(index));

        if example.is_none() {
            return Err(anyhow::anyhow!("Example not selected"));
        }

        let solution = solution.unwrap().clone();
        let example = example.unwrap().name.clone();
        let executor = self.problem.get_executor(solution, example, config)?;

        let handle = std::thread::spawn(move || {
            executor()
        });

        Ok(handle)
    }
}