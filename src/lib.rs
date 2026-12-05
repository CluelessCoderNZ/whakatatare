pub mod problem;
//mod ui;
pub mod parser;
pub mod history;
mod ui;
pub mod common;

pub use problem::Problem;
pub use problem::Solution;

pub fn enable_logger() {
    let _fmt_init = tracing_subscriber::fmt()
        .pretty()
        .with_file(false)
        .with_line_number(false)
        .try_init();
}