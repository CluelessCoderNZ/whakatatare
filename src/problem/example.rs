pub enum Example<In, Out> {
    Unknown {
        input: In
    },
    Known {
        input: In,
        expected: Out
    },
}

pub struct NamedExample<In, Out> {
    pub name: String,
    pub example: Example<In, Out>
}



impl<In, Out> Example<In, Out> {
    pub fn input(&self) -> &In {
        match self {
            Example::Unknown { input } => input,
            Example::Known { input, .. } => input
        }
    }

    pub fn expected_output(&self) -> Option<&Out> {
        match self {
            Example::Unknown {..} => None,
            Example::Known { input, expected } => Some(expected)
        }
    }
}

impl<In, Out> NamedExample<In, Out> {
    pub fn new(name: String, example: Example<In, Out>) -> Self {
        Self { name, example }
    }
}