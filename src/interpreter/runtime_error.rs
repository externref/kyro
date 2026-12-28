use crate::{diagnostics::Trace, interpreter::value::Value, parser::tokens::Token};

#[derive(Clone)]
pub struct RuntimeError {
    pub token: Token,
    pub value: Value,
    pub trace: Box<Trace>,
}

impl RuntimeError {
    pub fn new(token: Token, value: Value) -> Self {
        Self {
            token,
            value,
            trace: Box::default(),
        }
    }
}
