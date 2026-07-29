use crate::{
    interpreter::{
        callable::KyroCallable, interpreter::Interpreter, runtime_error::RuntimeError, value::Value,
    },
    parser::tokens::Token,
};
use std::rc::Rc;

pub fn get_number_method(n: f64, name: &Token) -> Result<Value, RuntimeError> {
    match name.lexeme.as_str() {
        "floor" => Ok(Value::Callable(Rc::new(FloorFn { n }))),
        "ceil" => Ok(Value::Callable(Rc::new(CeilFn { n }))),
        "round" => Ok(Value::Callable(Rc::new(RoundFn { n }))),
        "abs" => Ok(Value::Callable(Rc::new(AbsFn { n }))),
        "clamp" => Ok(Value::Callable(Rc::new(ClampFn { n }))),
        "round_to" => Ok(Value::Callable(Rc::new(RoundToFn { n }))),
        "sqrt" => Ok(Value::Callable(Rc::new(SqrtFn { n }))),
        "pow" => Ok(Value::Callable(Rc::new(PowFn { n }))),
        "to_hex" => Ok(Value::Callable(Rc::new(ToHexFn { n }))),
        "to_binary" => Ok(Value::Callable(Rc::new(ToBinaryFn { n }))),
        _ => Err(RuntimeError::Error {
            token: name.clone(),
            value: Value::String(format!("Undefined method '{}' on number.", name.lexeme)),
        }),
    }
}

pub struct FloorFn {
    pub n: f64,
}
impl KyroCallable for FloorFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.n.floor()))
    }
    fn name(&self) -> &str {
        "floor"
    }
}

pub struct CeilFn {
    pub n: f64,
}
impl KyroCallable for CeilFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.n.ceil()))
    }
    fn name(&self) -> &str {
        "ceil"
    }
}

pub struct RoundFn {
    pub n: f64,
}
impl KyroCallable for RoundFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.n.round()))
    }
    fn name(&self) -> &str {
        "round"
    }
}

pub struct AbsFn {
    pub n: f64,
}
impl KyroCallable for AbsFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.n.abs()))
    }
    fn name(&self) -> &str {
        "abs"
    }
}

pub struct ClampFn {
    pub n: f64,
}
impl KyroCallable for ClampFn {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let min = match iter.next().unwrap() {
            Value::Number(v) => v,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Min must be number.",
                    i.current_token.clone(),
                ));
            }
        };
        let max = match iter.next().unwrap() {
            Value::Number(v) => v,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Max must be number.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Number(self.n.max(min).min(max)))
    }
    fn name(&self) -> &str {
        "clamp"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["min".to_string(), "max".to_string()]
    }
}

pub struct RoundToFn {
    pub n: f64,
}
impl KyroCallable for RoundToFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let prec = match a.into_iter().next().unwrap_or(Value::Number(0.0)) {
            Value::Number(v) => v as i32,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Precision must be number.",
                    i.current_token.clone(),
                ));
            }
        };
        let factor = 10.0f64.powi(prec);
        Ok(Value::Number((self.n * factor).round() / factor))
    }
    fn name(&self) -> &str {
        "round_to"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["precision".to_string()]
    }
}

pub struct SqrtFn {
    pub n: f64,
}
impl KyroCallable for SqrtFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.n.sqrt()))
    }
    fn name(&self) -> &str {
        "sqrt"
    }
}

pub struct PowFn {
    pub n: f64,
}
impl KyroCallable for PowFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let exp = match a.into_iter().next().unwrap() {
            Value::Number(v) => v,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Exponent must be number.",
                    i.current_token.clone(),
                ));
            }
        };
        Ok(Value::Number(self.n.powf(exp)))
    }
    fn name(&self) -> &str {
        "pow"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["exponent".to_string()]
    }
}

pub struct ToHexFn {
    pub n: f64,
}
impl KyroCallable for ToHexFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::String(format!("{:x}", self.n as i64)))
    }
    fn name(&self) -> &str {
        "to_hex"
    }
}

pub struct ToBinaryFn {
    pub n: f64,
}
impl KyroCallable for ToBinaryFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::String(format!("{:b}", self.n as i64)))
    }
    fn name(&self) -> &str {
        "to_binary"
    }
}
