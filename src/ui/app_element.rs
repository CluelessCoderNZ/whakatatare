use strum::EnumIter;

#[derive(Copy, Clone, PartialEq, EnumIter)]
pub enum AppElement {
    ExampleCollection,
    SolverCollection,
    MainTabSelector,
    MainView,
}

impl AppElement {
    pub fn above(&self) -> Vec<AppElement> {
        match &self {
            AppElement::SolverCollection => vec![AppElement::ExampleCollection],
            AppElement::MainView => vec![AppElement::MainTabSelector],
            _ => vec![]
        }
    }

    pub fn below(&self) -> Vec<AppElement> {
        match &self {
            AppElement::ExampleCollection => vec![AppElement::SolverCollection],
            AppElement::MainTabSelector => vec![AppElement::MainView],
            _ => vec![]
        }
    }

    pub fn left_of(&self) -> Vec<AppElement> {
        match &self {
            AppElement::MainTabSelector => vec![AppElement::ExampleCollection],
            AppElement::MainView => vec![
                AppElement::SolverCollection,
                AppElement::ExampleCollection
            ],
            _ => vec![]
        }
    }

    pub fn right_of(&self) -> Vec<AppElement> {
        match &self {
            AppElement::ExampleCollection => vec![
                AppElement::MainView,
                AppElement::MainTabSelector
            ],
            AppElement::SolverCollection => vec![
                AppElement::MainView
            ],
            _ => vec![]
        }
    }
}