use crate::history::HistoryLog;
use crate::problem::RunResult;
use std::borrow::Borrow;
use std::fmt::Debug;
use std::rc::Rc;
use std::thread::JoinHandle;
use std::time::Instant;

#[derive(Clone)]
pub enum RunnerState<Output: PartialEq + Debug + Clone + Sync + Send> {
    Inactive,
    Running(Instant, Rc<JoinHandle<RunResult<Output>>>),
    Finished(Rc<RunResult<Output>>)
}

impl<Output: PartialEq + Debug + Clone + Sync + Send> RunnerState<Output> {
    pub fn run_result(&self) -> Option<&RunResult<Output>> {
        match self {
            RunnerState::Finished(result) => Some(result.borrow()),
            _ => None
        }
    }

    pub fn run_history(&self) -> Option<&HistoryLog> {
        self.run_result().and_then(|result| result.history.as_ref())
    }
}