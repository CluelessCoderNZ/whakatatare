use std::fmt::Debug;
use super::line_parser::LineInputParser;
use anyhow::Context;
use std::marker::PhantomData;
use std::str::FromStr;

pub struct DelimitedCollectionParser<T: FromStr> {
    delimiter: &'static str,
    _element: PhantomData<T>,
}

impl<T: FromStr> DelimitedCollectionParser<T> {
    pub fn new(delimiter: &'static str) -> Self {
        Self {
            delimiter,
            _element: PhantomData
        }
    }
}

impl Default for DelimitedCollectionParser<String> {
    fn default() -> Self {
        Self::new(",")
    }
}

impl<T> LineInputParser for DelimitedCollectionParser<T>
where
    T: FromStr + Debug,
    T::Err: std::error::Error + Send + Sync + 'static
{
    type LineOutput = Vec<T>;

    fn parse_line(&self, line: &str) -> anyhow::Result<Self::LineOutput> {
        line.split(self.delimiter).map(
            |token| T::from_str(token).context(format!("Failed to parse CSV token '{}'", token))
        ).collect()
    }
}