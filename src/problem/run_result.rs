use std::fmt::{Debug, Formatter};
use std::time::Duration;
use crate::history::HistoryLog;

pub struct RunResult<Output: PartialEq + Debug> {
    pub solution: String,
    pub example: String,

    pub expected: Option<Output>,

    pub result: Output,

    pub duration: Duration,
    pub history: Option<HistoryLog>
}

impl<Output: PartialEq + Debug> RunResult<Output> {
    pub fn success(&self) -> bool {
        match &self.expected {
            Some(expected) => self.result.eq(expected),
            None => true
        }
    }
}

impl<Output: PartialEq + Debug> Debug for RunResult<Output> {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        let success_marker = match self.success() {
            true => '✓',
            false => '✗'
        };

        write!(
            f,
            "{} '{}' ran '{}' in {:?}: {:?}",
            success_marker,
            self.solution,
            self.example,
            self.duration,
            self.result
        )?;

        if let Some(expected) = &self.expected {
            write!(f, ", expected {:?}", expected)?;
        }

        Ok(())
    }
}

