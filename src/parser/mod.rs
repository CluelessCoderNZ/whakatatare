mod line_parser;
mod delimited_collection_parser;

pub use delimited_collection_parser::DelimitedCollectionParser;
pub use line_parser::LineInputParser;
pub use line_parser::SimpleLineInputParser;
use std::fmt::Debug;


use anyhow::Context;
use std::marker::PhantomData;
use std::str::FromStr;


pub trait InputParser {
    type Output: Debug;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output>;
}


pub struct SimpleInputParser<T>
where T: FromStr
{
    _element: PhantomData<T>
}

impl<T: FromStr> Default for SimpleInputParser<T> {
    fn default() -> Self {
        Self { _element: PhantomData }
    }
}

impl<T> InputParser for SimpleInputParser<T>
where
    T: FromStr + Debug
{
    type Output = T;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output> {
        T::from_str(input).ok().context("Failed to parse input")
    }
}

