use std::marker::PhantomData;
use crate::parser::InputParser;

pub struct DualSectionParser<A: InputParser, B: InputParser> {
    _parser_a: PhantomData<A>,
    _parser_b: PhantomData<B>
}

fn split_parse<'a, P: InputParser>(input: &'a str, delimiter: &str) -> Option<(P::Output, &'a str)> {
    let (parser_input, remainder) = input.split_once(delimiter)?;
    let parser_output = P::parse_input(parser_input);

    Some((parser_output, remainder))
}

impl<A: InputParser, B: InputParser> InputParser for DualSectionParser<A, B> {
    type Output = (A::Output, B::Output);

    fn parse_input(input: &str) -> Self::Output {
        let (a_output, input) = split_parse::<A>(input, "\n\n")
            .expect("Can split parsing sections okay");
        let b_output = B::parse_input(input);

        (a_output, b_output)
    }
}