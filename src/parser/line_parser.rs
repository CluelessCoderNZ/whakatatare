use std::fmt::Debug;
use std::marker::PhantomData;
use std::str::FromStr;
use anyhow::Context;
use crate::parser::InputParser;

pub trait LineInputParser {
    type LineOutput: Debug;

    fn parse_line(&self, line: &str) -> anyhow::Result<Self::LineOutput>;
}

impl<T: LineInputParser> InputParser for T {
    type Output = Vec<T::LineOutput>;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output> {
        input.lines()
            .enumerate()
            .map(|(index, line)|
                self.parse_line(line)
                    .context(format!("Line: {index}"))
            )
            .collect()
    }
}

pub struct SimpleLineInputParser<T>
where
    T: FromStr
{
    _element: PhantomData<T>
}

impl<T: FromStr> Default for SimpleLineInputParser<T> {
    fn default() -> Self {
        Self { _element: PhantomData }
    }
}

impl<T> LineInputParser for SimpleLineInputParser<T>
where
    T: FromStr + Debug
{
    type LineOutput = T;

    fn parse_line(&self, line: &str) -> anyhow::Result<Self::LineOutput> {
        T::from_str(line).ok().context("Failed to parse line")
    }
}