use std::fmt::{Display, Formatter};
use tracing::{info, Level};
use whakatatare::common::grid::Grid2D;
use whakatatare::history::{FieldHandle, HistoryLogConfig};
use whakatatare::problem::{Problem, Solution};
use nu_ansi_term::Color;

fn fib(n: i32) -> i32 {
    info!(m = n + 1);
    if n <= 1 {
        1
    } else {
        fib(n - 1) + fib(n - 2)
    }
}

fn fast_fib(n: i32) -> i32 {
    let mut a = 0;
    let mut b = 0;
    let mut c = 0;

    info!(test="Hello World");

    for i in 0..=n {
        c = if i <= 1 {
            1
        } else {
            a + b
        };
        info!(i, a, b, c);

        a = b;
        b = c;
    }

    c
}

#[derive(Clone)]
pub enum GridElement {
    On,
    Off
}

impl Display for GridElement {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            GridElement::On => write!(f, "{}", Color::Red.paint("#")),
            GridElement::Off => write!(f, "{}", Color::DarkGray.paint(".")),
        }
    }
}

fn test_grid(n: i32) -> i32 {
    let mut grid = Grid2D::new(n as isize, n as isize, GridElement::Off);

    for point in grid.point_spiral_iter() {
        let element = grid.get_mut(point).unwrap();
        *element = GridElement::On;
        info!(%grid);
    }

    n*n
}

fn main() {
    tracing_subscriber::fmt().with_max_level(Level::DEBUG).init();

    let max_input = 40;

    let grid = Grid2D::new(100isize, 100isize, GridElement::On);

    let problem: Problem<String, u32, _> = Problem::new("Long Input")
        .named_input("Input", format!("{}", grid));

    problem.interactive();

    // let mut problem  = Problem::new("Fibonacci")
    //     .solution(fib)
    //     .solution(fast_fib)
    //     .solution(test_grid);
    //
    // for i in 0..=max_input {
    //     if i < max_input / 2 {
    //         problem = problem.example(i, fast_fib(i));
    //     } else {
    //
    //         problem = problem.input(i);
    //     }
    // }
    //
    //
    // problem.interactive()
}