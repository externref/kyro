use crate::{interpreter::value::Value, parser::tokens::Token};

pub enum RuntimeError {
    Error { token: Token, value: Value },
    Return(Value),
    Break,
    Continue,
}
