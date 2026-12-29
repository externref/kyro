use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::{Map, Value},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

static VERSION: &str = include_str!("../.version");

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "util".to_string(),
        superclasses: Vec::new(),
        class_variables: RefCell::new(Map::new()),
        methods: HashMap::new(),
        doc: Some("This module contains utility functions for conversions, shortcuts, and language features.".to_string()),
    });
    let mut fields = Map::new();
    fields.insert(
        "__name__".to_string(),
        Value::String("std:util".to_string()),
    );
    fields.insert(
        "to_string".to_string(),
        Value::Callable(Rc::new(ToStringFn)),
    );
    fields.insert("to_number".to_string(), Value::Callable(Rc::new(ToNumber)));
    fields.insert("info".to_string(), Value::Callable(Rc::new(InfoFn)));

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

pub struct InfoFn;

impl KyroCallable for InfoFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut map = Map::new();
        map.insert("language".to_string(), Value::String("kyro".to_string()));
        map.insert("version".to_string(), Value::String(VERSION.to_string()));

        Ok(Value::dict(map))
    }

    fn name(&self) -> &str {
        "info"
    }

    fn doc(&self) -> Option<&str> {
        Some("info about the language")
    }
}

pub struct ToStringFn;

impl KyroCallable for ToStringFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let str_val = interpreter.stringify(&first_arg);
        Ok(Value::String(str_val))
    }

    fn name(&self) -> &str {
        "to_string"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}

pub struct ToNumber;

impl KyroCallable for ToNumber {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        match first_arg {
            Value::Number(n) => Ok(Value::Number(n)),
            Value::String(s) => match s.trim().parse::<f64>() {
                Ok(n) => Ok(Value::Number(n)),
                Err(_) => Err(interpreter.raise_error(
                    "ValueError",
                    &format!("invalid number format: {s}"),
                    interpreter.current_token(),
                )),
            },
            Value::Bool(b) => {
                if b {
                    Ok(Value::Number(1.0))
                } else {
                    Ok(Value::Number(0.0))
                }
            }
            Value::Nil => Ok(Value::Number(0.0)),
            _ => Err(interpreter.raise_error(
                "TypeError",
                "cannot convert this type to a number",
                interpreter.current_token(),
            )),
        }
    }

    fn name(&self) -> &str {
        "to_number"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}
