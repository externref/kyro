use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::{Map, Value},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "os".to_string(),
        superclasses: Vec::new(),
        class_variables: RefCell::new(Map::new()),
        methods: HashMap::new(),
        doc: Some("This module contains functions for interacting with the operating system, command-line arguments, and environment variables.".to_string()),
    });
    let mut fields = Map::new();
    fields.insert("__name__".to_string(), Value::String("std:os".to_string()));
    fields.insert("args".to_string(), Value::Callable(Rc::new(ArgsFn)));
    fields.insert(
        "load_dotenv".to_string(),
        Value::Callable(Rc::new(LoadDotenvFn)),
    );
    fields.insert("get_env".to_string(), Value::Callable(Rc::new(GetEnvFn)));
    fields.insert("set_env".to_string(), Value::Callable(Rc::new(SetEnvFn)));
    fields.insert("get_envs".to_string(), Value::Callable(Rc::new(GetEnvsFn)));
    fields.insert("exit".to_string(), Value::Callable(Rc::new(ExitFn)));
    fields.insert("get_pid".to_string(), Value::Callable(Rc::new(GetPidFn)));
    fields.insert("platform".to_string(), Value::Callable(Rc::new(PlatformFn)));
    fields.insert("arch".to_string(), Value::Callable(Rc::new(ArchFn)));
    fields.insert(
        "current_dir".to_string(),
        Value::Callable(Rc::new(CurrentDirFn)),
    );
    fields.insert(
        "set_current_dir".to_string(),
        Value::Callable(Rc::new(SetCurrentDirFn)),
    );
    fields.insert("execute".to_string(), Value::Callable(Rc::new(ExecuteFn)));

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

pub struct ArgsFn;

impl KyroCallable for ArgsFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args: Vec<Value> = std::env::args().map(Value::String).collect();
        if !interpreter.bundle.is_empty()
            && let Some(program) = args.first().cloned()
        {
            args.insert(1, program);
        }
        if let Some(script) = &interpreter.project_script {
            args[1] = Value::String(script.clone());
        }
        Ok(Value::list(args))
    }

    fn name(&self) -> &str {
        "args"
    }
}

pub struct LoadDotenvFn;

impl KyroCallable for LoadDotenvFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let path = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Path must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        let content = std::fs::read_to_string(&path).map_err(|e| {
            interpreter.raise_error(
                "IOError",
                &format!("Failed to read dotenv file: {}", e),
                interpreter.current_token(),
            )
        })?;

        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((key, val)) = trimmed.split_once('=') {
                let key = key.trim();
                let val = val.trim().trim_matches(|c| c == '"' || c == '\'');
                unsafe {
                    std::env::set_var(key, val);
                }
            }
        }

        Ok(Value::Nil)
    }

    fn name(&self) -> &str {
        "load_dotenv"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        if param_name == "path" {
            Some(Ok(Value::String(".env".to_string())))
        } else {
            None
        }
    }
}

pub struct GetEnvFn;

impl KyroCallable for GetEnvFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let key = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Environment variable key must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        match std::env::var(key) {
            Ok(val) => Ok(Value::String(val)),
            Err(_) => Ok(Value::Nil),
        }
    }

    fn name(&self) -> &str {
        "get_env"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["key".to_string()]
    }
}

pub struct SetEnvFn;

impl KyroCallable for SetEnvFn {
    fn arity(&self) -> usize {
        2
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap();
        let second_arg = args_iter.next().unwrap();

        let key = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Key must be a string.",
                    interpreter.current_token(),
                ));
            }
        };
        let value = match second_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Value must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        unsafe {
            std::env::set_var(key, value);
        }
        Ok(Value::Nil)
    }

    fn name(&self) -> &str {
        "set_env"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["key".to_string(), "value".to_string()]
    }
}

pub struct GetEnvsFn;

impl KyroCallable for GetEnvsFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut env_list = Vec::new();
        for (key, val) in std::env::vars() {
            let pair = vec![Value::String(key), Value::String(val)];
            env_list.push(Value::list(pair));
        }

        Ok(Value::list(env_list))
    }

    fn name(&self) -> &str {
        "get_envs"
    }
}

pub struct ExitFn;

impl KyroCallable for ExitFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let code = match first_arg {
            Value::Number(n) => n as i32,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Exit code must be a number.",
                    interpreter.current_token(),
                ));
            }
        };
        std::process::exit(code);
    }

    fn name(&self) -> &str {
        "exit"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["code".to_string()]
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        if param_name == "code" {
            Some(Ok(Value::Number(0.0)))
        } else {
            None
        }
    }
}

pub struct GetPidFn;

impl KyroCallable for GetPidFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        Ok(Value::Number(std::process::id() as f64))
    }

    fn name(&self) -> &str {
        "get_pid"
    }
}

pub struct PlatformFn;

impl KyroCallable for PlatformFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        Ok(Value::String(std::env::consts::OS.to_string()))
    }

    fn name(&self) -> &str {
        "platform"
    }
}

pub struct ArchFn;

impl KyroCallable for ArchFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        _interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        Ok(Value::String(std::env::consts::ARCH.to_string()))
    }

    fn name(&self) -> &str {
        "arch"
    }
}

pub struct CurrentDirFn;

impl KyroCallable for CurrentDirFn {
    fn arity(&self) -> usize {
        0
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        _arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        match std::env::current_dir() {
            Ok(path) => Ok(Value::String(path.to_string_lossy().into_owned())),
            Err(e) => Err(interpreter.raise_error(
                "IOError",
                &format!("Failed to retrieve current working directory: {}", e),
                interpreter.current_token(),
            )),
        }
    }

    fn name(&self) -> &str {
        "current_dir"
    }
}

pub struct SetCurrentDirFn;

impl KyroCallable for SetCurrentDirFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let path = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Path must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        match std::env::set_current_dir(&path) {
            Ok(_) => Ok(Value::Nil),
            Err(e) => Err(interpreter.raise_error(
                "IOError",
                &format!("Failed to set current working directory: {}", e),
                interpreter.current_token(),
            )),
        }
    }

    fn name(&self) -> &str {
        "set_current_dir"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct ExecuteFn;

impl KyroCallable for ExecuteFn {
    fn arity(&self) -> usize {
        1
    }

    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap();
        let second_arg = args_iter.next().unwrap();

        let command = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Command must be a string.",
                    interpreter.current_token(),
                ));
            }
        };

        let args_list = match second_arg {
            Value::List(list_ref) => list_ref,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Command arguments must be supplied as a list.",
                    interpreter.current_token(),
                ));
            }
        };

        let mut cmd_args = Vec::new();
        for val in args_list.borrow().iter() {
            match val {
                Value::String(s) => cmd_args.push(s.clone()),
                _ => {
                    return Err(interpreter.raise_error(
                        "TypeError",
                        "All command arguments must be strings.",
                        interpreter.current_token(),
                    ));
                }
            }
        }

        match std::process::Command::new(&command)
            .args(&cmd_args)
            .output()
        {
            Ok(output) => {
                let exit_code = output.status.code().unwrap_or(-1) as f64;
                let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
                let stderr = String::from_utf8_lossy(&output.stderr).into_owned();

                let mut result = Map::new();
                result.insert("exit_code".to_string(), Value::Number(exit_code));
                result.insert("stdout".to_string(), Value::String(stdout));
                result.insert("stderr".to_string(), Value::String(stderr));

                Ok(Value::dict(result))
            }
            Err(e) => Err(interpreter.raise_error(
                "IOError",
                &format!("Failed to execute process '{}': {}", command, e),
                interpreter.current_token(),
            )),
        }
    }

    fn name(&self) -> &str {
        "execute"
    }

    fn parameter_names(&self) -> Vec<String> {
        vec!["command".to_string(), "args".to_string()]
    }

    fn default_value(
        &self,
        _interpreter: &mut Interpreter,
        param_name: &str,
    ) -> Option<Result<Value, RuntimeError>> {
        if param_name == "args" {
            Some(Ok(Value::list(Vec::new())))
        } else {
            None
        }
    }
}
