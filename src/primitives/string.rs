use crate::{
    interpreter::{
        callable::KyroCallable, interpreter::Interpreter, runtime_error::RuntimeError, value::Value,
    },
    parser::tokens::Token,
};
use std::{cell::RefCell, rc::Rc};

pub fn get_string_method(s: String, name: &Token) -> Result<Value, RuntimeError> {
    match name.lexeme.as_str() {
        "len" => Ok(Value::Callable(Rc::new(LenFn { s }))),
        "slice" => Ok(Value::Callable(Rc::new(SliceFn { s }))),
        "split" => Ok(Value::Callable(Rc::new(SplitFn { s }))),
        "trim" => Ok(Value::Callable(Rc::new(TrimFn { s }))),
        "contains" => Ok(Value::Callable(Rc::new(ContainsFn { s }))),
        "to_lower" => Ok(Value::Callable(Rc::new(ToLowerFn { s }))),
        "to_upper" => Ok(Value::Callable(Rc::new(ToUpperFn { s }))),
        "replace" => Ok(Value::Callable(Rc::new(ReplaceFn { s }))),
        "starts_with" => Ok(Value::Callable(Rc::new(StartsWithFn { s }))),
        "ends_with" => Ok(Value::Callable(Rc::new(EndsWithFn { s }))),
        "index_of" => Ok(Value::Callable(Rc::new(IndexOfFn { s }))),
        "repeat" => Ok(Value::Callable(Rc::new(RepeatFn { s }))),
        "to_number" => Ok(Value::Callable(Rc::new(ToNumberFn { s }))),
        _ => Err(RuntimeError::Error {
            token: name.clone(),
            value: Value::String(format!("Undefined method '{}' on string.", name.lexeme)),
        }),
    }
}

pub struct LenFn {
    pub s: String,
}
impl KyroCallable for LenFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.s.chars().count() as f64))
    }
    fn name(&self) -> &str {
        "len"
    }
}

pub struct SliceFn {
    pub s: String,
}
impl KyroCallable for SliceFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let start = match iter.next().unwrap() {
            Value::Number(n) => n as usize,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Start must be a number.",
                    i.current_token.clone(),
                ));
            }
        };
        let chars: Vec<char> = self.s.chars().collect();
        let end = match iter.next() {
            Some(Value::Number(n)) => n as usize,
            _ => chars.len(),
        };
        if start > end || end > chars.len() {
            return Err(i.raise_error(
                "IndexError",
                "Slice out of bounds.",
                i.current_token.clone(),
            ));
        }
        Ok(Value::String(chars[start..end].iter().collect()))
    }
    fn name(&self) -> &str {
        "slice"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["start".to_string(), "end".to_string()]
    }
}

pub struct SplitFn {
    pub s: String,
}
impl KyroCallable for SplitFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let sep = match a.into_iter().next().unwrap() {
            Value::String(s) => s,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Separator must be string.",
                    i.current_token.clone(),
                ));
            }
        };
        let parts: Vec<Value> = self
            .s
            .split(&sep)
            .map(|p| Value::String(p.to_string()))
            .collect();
        Ok(Value::List(Rc::new(RefCell::new(parts))))
    }
    fn name(&self) -> &str {
        "split"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["separator".to_string()]
    }
}

pub struct TrimFn {
    pub s: String,
}
impl KyroCallable for TrimFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::String(self.s.trim().to_string()))
    }
    fn name(&self) -> &str {
        "trim"
    }
}

pub struct ContainsFn {
    pub s: String,
}
impl KyroCallable for ContainsFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let sub = a.into_iter().next().unwrap().to_string();
        Ok(Value::Bool(self.s.contains(&sub)))
    }
    fn name(&self) -> &str {
        "contains"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["substring".to_string()]
    }
}

pub struct ToLowerFn {
    pub s: String,
}
impl KyroCallable for ToLowerFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::String(self.s.to_lowercase()))
    }
    fn name(&self) -> &str {
        "to_lower"
    }
}

pub struct ToUpperFn {
    pub s: String,
}
impl KyroCallable for ToUpperFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::String(self.s.to_uppercase()))
    }
    fn name(&self) -> &str {
        "to_upper"
    }
}

pub struct ReplaceFn {
    pub s: String,
}
impl KyroCallable for ReplaceFn {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let old = iter.next().unwrap().to_string();
        let new_str = iter.next().unwrap().to_string();
        Ok(Value::String(self.s.replace(&old, &new_str)))
    }
    fn name(&self) -> &str {
        "replace"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["old".to_string(), "new_str".to_string()]
    }
}

pub struct StartsWithFn {
    pub s: String,
}
impl KyroCallable for StartsWithFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let prefix = a.into_iter().next().unwrap().to_string();
        Ok(Value::Bool(self.s.starts_with(&prefix)))
    }
    fn name(&self) -> &str {
        "starts_with"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["prefix".to_string()]
    }
}

pub struct EndsWithFn {
    pub s: String,
}
impl KyroCallable for EndsWithFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let suffix = a.into_iter().next().unwrap().to_string();
        Ok(Value::Bool(self.s.ends_with(&suffix)))
    }
    fn name(&self) -> &str {
        "ends_with"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["suffix".to_string()]
    }
}

pub struct IndexOfFn {
    pub s: String,
}
impl KyroCallable for IndexOfFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let sub = a.into_iter().next().unwrap().to_string();
        match self.s.find(&sub) {
            Some(idx) => Ok(Value::Number(idx as f64)),
            None => Ok(Value::Number(-1.0)),
        }
    }
    fn name(&self) -> &str {
        "index_of"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["substring".to_string()]
    }
}

pub struct RepeatFn {
    pub s: String,
}
impl KyroCallable for RepeatFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let count = match a.into_iter().next().unwrap() {
            Value::Number(n) => n as usize,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Count must be a number.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::String(self.s.repeat(count)))
    }
    fn name(&self) -> &str {
        "repeat"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["count".to_string()]
    }
}

pub struct ToNumberFn {
    pub s: String,
}
impl KyroCallable for ToNumberFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        match self.s.trim().parse::<f64>() {
            Ok(n) => Ok(Value::Number(n)),
            Err(_) => Err(i.raise_error(
                "ValueError",
                "Cannot parse string to number.",
                i.current_token.clone(),
            )),
        }
    }
    fn name(&self) -> &str {
        "to_number"
    }
}
