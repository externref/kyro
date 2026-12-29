use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::{Map, Value},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    io::{self, IsTerminal, Write},
    rc::Rc,
};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "io".to_string(),
        superclasses: Vec::new(),
        methods: HashMap::new(),
        class_variables: RefCell::new(Map::new()),
        doc: Some("This module contains functions related to input/output operations for communicating with the console.".to_string()),
    });

    let mut fields = Map::new();
    fields.insert("__name__".to_string(), Value::String("std:io".to_string()));
    fields.insert("print".to_string(), Value::Callable(Rc::new(Print)));
    fields.insert("println".to_string(), Value::Callable(Rc::new(Println)));
    fields.insert("input".to_string(), Value::Callable(Rc::new(Input)));
    fields.insert(
        "read_secret".to_string(),
        Value::Callable(Rc::new(ReadSecret)),
    );
    fields.insert("clear".to_string(), Value::Callable(Rc::new(Clear)));
    fields.insert("flush".to_string(), Value::Callable(Rc::new(Flush)));
    fields.insert("write_err".to_string(), Value::Callable(Rc::new(WriteErr)));
    fields.insert("is_tty".to_string(), Value::Callable(Rc::new(IsTty)));
    fields.insert("color".to_string(), Value::Callable(Rc::new(Color)));
    fields.insert(
        "set_cursor".to_string(),
        Value::Callable(Rc::new(SetCursor)),
    );

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

pub struct Print;
impl KyroCallable for Print {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments
            .into_iter()
            .next()
            .unwrap_or(Value::String("".to_string()));
        let str_val = interpreter.stringify(&first_arg);
        print!("{}", str_val);
        let _ = io::stdout().flush();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "print"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "value" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct Println;
impl KyroCallable for Println {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments
            .into_iter()
            .next()
            .unwrap_or(Value::String("".to_string()));
        let str_val = interpreter.stringify(&first_arg);
        println!("{}", str_val);
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "println"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "value" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct Input;
impl KyroCallable for Input {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments
            .into_iter()
            .next()
            .unwrap_or(Value::String("".to_string()));
        let str_val = interpreter.stringify(&first_arg);
        print!("{}", str_val);

        if let Err(e) = io::stdout().flush() {
            return Err(interpreter.raise_error(
                "TypeError",
                &format!("Failed to flush stdout: {e}"),
                interpreter.current_token(),
            ));
        }

        let mut buffer = String::new();
        match io::stdin().read_line(&mut buffer) {
            Ok(_) => {
                let trimmed = buffer
                    .trim_end_matches(|c| c == '\r' || c == '\n')
                    .to_string();
                Ok(Value::String(trimmed))
            }
            Err(e) => Err(interpreter.raise_error(
                "IOError",
                &format!("Failed to read input: {e}"),
                interpreter.current_token(),
            )),
        }
    }
    fn name(&self) -> &str {
        "input"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["prompt".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "prompt" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct ReadSecret;
impl KyroCallable for ReadSecret {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let prompt_arg = arguments
            .into_iter()
            .next()
            .unwrap_or(Value::String("".to_string()));
        let prompt = interpreter.stringify(&prompt_arg);
        print!("{}", prompt);
        let _ = io::stdout().flush();

        let mut buffer = String::new();
        match io::stdin().read_line(&mut buffer) {
            Ok(_) => {
                let trimmed = buffer
                    .trim_end_matches(|c| c == '\r' || c == '\n')
                    .to_string();
                Ok(Value::String(trimmed))
            }
            Err(e) => Err(interpreter.raise_error(
                "IOError",
                &format!("Failed to read secret input: {e}"),
                interpreter.current_token(),
            )),
        }
    }
    fn name(&self) -> &str {
        "read_secret"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["prompt".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "prompt" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct Clear;
impl KyroCallable for Clear {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        print!("\x1b[2J\x1B[1;1H");
        let _ = io::stdout().flush();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "clear"
    }
}

pub struct Flush;
impl KyroCallable for Flush {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let _ = io::stdout().flush();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "flush"
    }
}

pub struct WriteErr;
impl KyroCallable for WriteErr {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments
            .into_iter()
            .next()
            .unwrap_or(Value::String("".to_string()));
        let str_val = interpreter.stringify(&first_arg);
        eprintln!("{}", str_val);
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "write_err"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "value" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct IsTty;
impl KyroCallable for IsTty {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let is_terminal = match a.first() {
            None => io::stdout().is_terminal(),
            Some(Value::String(stream)) if stream == "stdout" => io::stdout().is_terminal(),
            Some(Value::String(stream)) if stream == "stderr" => io::stderr().is_terminal(),
            Some(Value::String(stream)) if stream == "stdin" => io::stdin().is_terminal(),
            _ => {
                let message = "Argument to is_tty() must be 'stdout', 'stderr' or 'stdin'.";
                return Err(i.raise_error("ValueError", message, i.current_token()));
            }
        };
        Ok(Value::Bool(is_terminal))
    }
    fn name(&self) -> &str {
        "is_tty"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["stream".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        (p == "stream").then(|| Ok(Value::String("stdout".to_string())))
    }
}

pub struct Color;
impl KyroCallable for Color {
    fn arity(&self) -> usize {
        2
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut iter = arguments.into_iter();
        let text_arg = iter.next().unwrap();
        let color_arg = iter.next().unwrap();

        let text = interpreter.stringify(&text_arg);
        let color_name = match color_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Second argument 'color_name' must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        let code = match color_name.to_lowercase().as_str() {
            "red" => "\x1b[31m",
            "green" => "\x1b[32m",
            "yellow" => "\x1b[33m",
            "blue" => "\x1b[34m",
            "magenta" => "\x1b[35m",
            "cyan" => "\x1b[36m",
            "bold" => "\x1b[1m",
            "dim" => "\x1b[2m",
            _ => "",
        };

        if code.is_empty() {
            Ok(Value::String(text))
        } else {
            Ok(Value::String(format!("{code}{text}\x1b[0m")))
        }
    }
    fn name(&self) -> &str {
        "color"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["text".to_string(), "color_name".to_string()]
    }
}

pub struct SetCursor;
impl KyroCallable for SetCursor {
    fn arity(&self) -> usize {
        2
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut iter = arguments.into_iter();
        let x_arg = iter.next().unwrap();
        let y_arg = iter.next().unwrap();

        let x = match x_arg {
            Value::Number(n) => n as usize,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Column 'x' must be a number.",
                    interpreter.current_token(),
                ));
            }
        };

        let y = match y_arg {
            Value::Number(n) => n as usize,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Row 'y' must be a number.",
                    interpreter.current_token(),
                ));
            }
        };

        print!("\x1b[{y};{x}H");
        let _ = io::stdout().flush();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "set_cursor"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["x".to_string(), "y".to_string()]
    }
}
