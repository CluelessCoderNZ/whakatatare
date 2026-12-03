pub trait Solution<Input, Output>:  Sync + Send {
    fn name(&self) -> &str;

    fn solve(&self, input: Input) -> Output;
}

impl<F, In, Out> Solution<In, Out> for F
where F: Fn(In) -> Out + Sync + Send
{
    fn name(&self) -> &str {
        std::any::type_name::<F>()
    }

    fn solve(&self, input: In) -> Out {
        self(input)
    }
}
