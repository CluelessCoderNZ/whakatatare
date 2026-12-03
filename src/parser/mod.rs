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


#[derive(Default)]
pub struct SimpleInputParser<T>
where
    T: FromStr,
    T::Err: std::error::Error + Send + Sync + 'static
{
    _element: PhantomData<T>
}

impl<T> InputParser for SimpleInputParser<T>
where
    T: FromStr + Debug,
    T::Err: std::error::Error + Send + Sync + 'static
{
    type Output = T;

    fn parse_input(&self, input: &str) -> anyhow::Result<Self::Output> {
        T::from_str(input).context("Failed to parse input")
    }
}

