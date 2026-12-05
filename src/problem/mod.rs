mod run_result;
mod solution;
mod example;

pub use example::Example;
pub use run_result::RunResult;
use std::collections::HashMap;
use std::fmt::{Debug, Display};
use std::sync::Arc;
use anyhow::Context;
use itertools::Itertools;
use tracing::{debug, error, event, info, info_span, warn};
use tracing_core::Level;
pub use solution::Solution;
use crate::history::{HistoryLog, HistoryLogConfig};
pub use crate::problem::example::NamedExample;
use crate::{enable_logger, ui};

pub struct Problem<Input, Output, ExampleInput = &'static str>
{
    name: String,
    examples: Vec<NamedExample<ExampleInput, Output>>,
    solutions: HashMap<String, Arc<dyn Solution<Input, Output>>>
}

impl<Input, Output, ExampleInput> Problem<Input, Output, ExampleInput> {
    pub fn name(&self) -> &str {
        self.name.as_str()
    }

    pub fn get_example_by_name<N: ToString>(&self, key: N) -> Option<&NamedExample<ExampleInput, Output>> {
        let key = key.to_string();

        self.examples.iter()
            .filter(|example| key == example.name)
            .next()
    }

    pub fn named_example<N: ToString>(mut self, name: N, input: ExampleInput, expected: Output) -> Self {
        let name = name.to_string();
        assert!(
            self.get_example_by_name(&name).is_none(),
            "Input name is not unique '{name}'"
        );

        self.examples.push(NamedExample::new(
            name,
            Example::Known {
                input,
                expected
            }
        ));

        self
    }

    pub fn named_input<N: ToString>(mut self, name: N, input: ExampleInput) -> Self {
        let name = name.to_string();
        assert!(
            self.get_example_by_name(&name).is_none(),
            "Input name is not unique '{name}'"
        );

        self.examples.push(NamedExample::new(
            name,
            Example::Unknown {
                input
            }
        ));

        self
    }

    pub fn solution<S>(mut self, solver: S) -> Self
    where
        S: Solution<Input, Output> + 'static
    {
        self.solutions.insert(
            solver.name().to_string(),
            Arc::new(solver) as Arc<dyn Solution<Input, Output>>
        );

        self
    }

    pub fn named_solution<N, S>(mut self, name: N, solver: S) -> Self
    where
        N: ToString,
        S: Solution<Input, Output> + 'static
    {
        self.solutions.insert(
            name.to_string(),
            Arc::new(solver) as Arc<dyn Solution<Input, Output>>
        );

        self
    }

    pub fn get_solution_names(&self) -> impl Iterator<Item=&String> {
        self.solutions
            .keys()
            .sorted()
            .map(|name| name)
    }

    pub fn get_examples(&self) -> impl Iterator<Item=&NamedExample<ExampleInput, Output>> {
        self.examples
            .iter()
            .sorted_by_key(|example| example.example.expected_output().is_none())
    }
}

impl<Input, Output, ExampleInput> Problem<Input, Output, ExampleInput>
    where ExampleInput: Display
{
    pub fn example(self, input: ExampleInput, expected: Output) -> Self {
        self.named_example(
            format!("{input}"),
            input,
            expected
        )
    }

    pub fn input(self, input: ExampleInput) -> Self {
        self.named_input(
            format!("{input}"),
            input
        )
    }
}

impl<Input, Output, ExampleInput> Problem<Input, Output, ExampleInput>
where
    Input: Clone + TryFrom<ExampleInput> + Debug + Sync + Send + 'static,
    ExampleInput: Clone + Display + Sync + Send,
    Output: Clone + PartialEq + Debug + Sync + Send + 'static
{
    pub fn new<N: ToString>(name: N) -> Self {
        Self {
            name: name.to_string(),
            examples: Vec::new(),
            solutions: HashMap::new(),
        }
    }

    pub fn get_executor<NS: ToString, NE: ToString>(
        &self,
        solver_name: NS,
        example_name: NE,
        history_config: Option<HistoryLogConfig>
    ) -> anyhow::Result<Box<dyn FnOnce() -> RunResult<Output> + 'static + Sync + Send>> {
        let solver_name = solver_name.to_string();
        let example_name = example_name.to_string();

        let solver = self.solutions
            .get(&solver_name)
            .context(format!("Solution with name '{:?}' not found", solver_name))?
            .clone();

        let example = &self.get_example_by_name(&example_name)
            .context(format!("Example with name '{:?}' not found", example_name))?
            .example;

        let input: Input = example.input()
            .clone().try_into().ok()
            .context("Failed to convert example into solver input")?;

        let expected = self.get_example_by_name(&example_name)
            .and_then(|example| example.example.expected_output())
            .cloned();

        let executor = Box::new(move || {
            let start_time = std::time::Instant::now();

            let (result, history) = match history_config {
                Some(config) => {
                    let (result, history) = HistoryLog::collect_history(
                        config,
                        || solver.solve(input.clone())
                    );

                    (result, Some(history))
                },
                None => (solver.solve(input.clone()), None)
            };
            let duration = start_time.elapsed();

            RunResult {
                solution: solver_name,
                example: example_name,
                expected,
                result,
                duration,
                history
            }
        });

        Ok(executor)
    }

    pub fn solve_example<NS: ToString, NE: ToString>(
        &self,
        solver_name: NS,
        example_name: NE,
        history_config: Option<HistoryLogConfig>
    ) -> anyhow::Result<RunResult<Output>> {
        let executor = self.get_executor(solver_name, example_name, history_config)?;
        Ok(executor())
    }

    pub fn solve_examples_with<N: ToString>(
        &self,
        solver_name: N
    ) -> anyhow::Result<Vec<RunResult<Output>>> {
        let solver_name = solver_name.to_string();

        let mut results = vec![];

        let solver_span = info_span!("Running ", solver = solver_name.clone());
        let _solver_guard = solver_span.enter();

        for example in self.get_examples() {
            let example_span = info_span!("Running ", example = example.name.clone());
            let _example_guard = example_span.enter();

            let result = self.solve_example(
                solver_name.clone(),
                example.name.clone(),
                None
            )?;

            match (result.success(), result.expected.is_some()) {
                (true, true) => info!("{:?}", result),
                (true, false) => warn!("{:?}", result),
                _ => error!("{:?}", result)
            }

            if let Some(history) = result.history.as_ref() {
                debug!("{:#?}", history)
            }

            results.push(result)
        }

        Ok(results)
    }

    pub fn test_with<N: ToString>(
        &self,
        solver_name: N
    ) -> Vec<RunResult<Output>> {
        let solver_name = solver_name.to_string();

        let mut results = vec![];

        let solver_span = info_span!("Running ", solver = solver_name.clone());
        let _solver_guard = solver_span.enter();

        let known_examples = self.get_examples()
            .filter(|example|
                example.example.expected_output().is_none()
            );

        for example in known_examples {
            let example_span = info_span!("Running ", example = example.name.clone());
            let _example_guard = example_span.enter();

            let result = self.solve_example(
                solver_name.clone(),
                example.name.clone(),
                None
            ).expect("Invalid solver name");

            match (result.success(), result.expected.is_some()) {
                (true, true) => info!("{:?}", result),
                (true, false) => warn!("{:?}", result),
                _ => error!("{:?}", result)
            }

            assert!(result.success());

            results.push(result)
        }

        results
    }

    pub fn solve(&self) -> Vec<RunResult<Output>> {
        enable_logger();

        let mut results = vec![];

        for solver_name in self.get_solution_names() {
            let solver_results = self.solve_examples_with(solver_name).unwrap();
            results.extend(solver_results);
        }

        results
    }

    pub fn test(&self) -> Vec<RunResult<Output>> {
        enable_logger();

        let mut results = vec![];

        for solver_name in self.get_solution_names() {
            let solver_results = self.test_with(solver_name);
            results.extend(solver_results);
        }

        results
    }

    pub fn interactive(&self) {
        ui::Application::start(&self)
            .expect("Could not start interactive terminal");
    }
}