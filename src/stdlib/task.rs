use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    task::{GroupKind, Outcome, Task},
    value::{Map, Value},
};
use std::{cell::RefCell, collections::HashMap, process::Stdio, rc::Rc, time::Duration};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "task".to_string(),
        superclasses: Vec::new(),
        class_variables: RefCell::new(Map::new()),
        methods: HashMap::new(),
        doc: Some("This module contains functions to run and wait for tasks.".to_string()),
    });

    let functions: [Rc<dyn KyroCallable>; 7] = [
        Rc::new(Sleep),
        Rc::new(All),
        Rc::new(Race),
        Rc::new(Timeout),
        Rc::new(ReadFile),
        Rc::new(WriteFile),
        Rc::new(Execute),
    ];
    let mut fields: Map = functions
        .into_iter()
        .map(|function| (function.name().to_string(), Value::Callable(function)))
        .collect();
    fields.insert(
        "__name__".to_string(),
        Value::String("std:task".to_string()),
    );

    Value::Instance(Rc::new(RefCell::new(KyroInstance { class, fields })))
}

fn type_error(i: &Interpreter, message: &str) -> RuntimeError {
    i.raise_error("TypeError", message, i.current_token())
}

fn milliseconds(
    i: &Interpreter,
    value: Option<Value>,
    function: &str,
) -> Result<f64, RuntimeError> {
    let Some(Value::Number(ms)) = value else {
        let message = format!("Argument 'ms' to {function}() must be a number.");
        return Err(type_error(i, &message));
    };
    if ms.is_nan() || ms < 0.0 {
        let message = format!("Argument 'ms' to {function}() must not be negative.");
        return Err(i.raise_error("ValueError", &message, i.current_token()));
    }
    Ok(ms)
}

fn string(i: &Interpreter, value: Option<Value>, message: &str) -> Result<String, RuntimeError> {
    match value {
        Some(Value::String(s)) => Ok(s),
        _ => Err(type_error(i, message)),
    }
}

fn sleep(i: &mut Interpreter, ms: f64) -> Result<Rc<Task>, RuntimeError> {
    let duration = Duration::try_from_secs_f64(ms / 1000.0).unwrap_or(Duration::MAX);
    i.spawn_outside("sleep", async move {
        tokio::time::sleep(duration).await;
        Ok(Box::new(|| Value::Nil) as _)
    })
}

fn task_list(
    i: &Interpreter,
    value: Option<Value>,
    function: &str,
) -> Result<Vec<Rc<Task>>, RuntimeError> {
    let message = format!("Argument to {function}() must be a list of tasks.");
    let Some(Value::List(list)) = value else {
        return Err(type_error(i, &message));
    };
    let mut tasks = Vec::new();
    for value in list.borrow().iter() {
        match value {
            Value::Task(task) => tasks.push(task.clone()),
            _ => return Err(type_error(i, &message)),
        }
    }
    Ok(tasks)
}

pub struct Sleep;
impl KyroCallable for Sleep {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let ms = milliseconds(i, a.into_iter().next(), "sleep")?;
        Ok(Value::Task(sleep(i, ms)?))
    }
    fn name(&self) -> &str {
        "sleep"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["ms".to_string()]
    }
}

pub struct All;
impl KyroCallable for All {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let tasks = task_list(i, a.into_iter().next(), "all")?;
        Ok(Value::Task(i.spawn_group("all", GroupKind::All, tasks)))
    }
    fn name(&self) -> &str {
        "all"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["tasks".to_string()]
    }
}

pub struct Race;
impl KyroCallable for Race {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let tasks = task_list(i, a.into_iter().next(), "race")?;
        if tasks.is_empty() {
            let message = "Argument to race() must not be empty.";
            return Err(i.raise_error("ValueError", message, i.current_token()));
        }
        Ok(Value::Task(i.spawn_group("race", GroupKind::Race, tasks)))
    }
    fn name(&self) -> &str {
        "race"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["tasks".to_string()]
    }
}

pub struct Timeout;
impl KyroCallable for Timeout {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let Some(Value::Task(task)) = iter.next() else {
            return Err(type_error(
                i,
                "Argument 'task' to timeout() must be a task.",
            ));
        };
        let ms = milliseconds(i, iter.next(), "timeout")?;
        let tasks = vec![task, sleep(i, ms)?];
        let group = i.spawn_group("timeout", GroupKind::Timeout(ms), tasks);
        Ok(Value::Task(group))
    }
    fn name(&self) -> &str {
        "timeout"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["task".to_string(), "ms".to_string()]
    }
}

pub struct ReadFile;
impl KyroCallable for ReadFile {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let message = "Argument to read_file() must be a string path.";
        let path = string(i, a.into_iter().next(), message)?;
        let task = i.spawn_outside("read_file", async move {
            match tokio::fs::read_to_string(&path).await {
                Ok(content) => Ok(Box::new(|| Value::String(content)) as _),
                Err(e) => Err(("IOError", format!("Failed to read file '{path}': {e}"))),
            }
        })?;
        Ok(Value::Task(task))
    }
    fn name(&self) -> &str {
        "read_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string()]
    }
}

pub struct WriteFile;
impl KyroCallable for WriteFile {
    fn arity(&self) -> usize {
        2
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let message = "Argument 'path' to write_file() must be a string.";
        let path = string(i, iter.next(), message)?;
        let content = i.stringify(&iter.next().unwrap_or(Value::Nil));
        let task = i.spawn_outside("write_file", async move {
            match tokio::fs::write(&path, content).await {
                Ok(()) => Ok(Box::new(|| Value::Nil) as _),
                Err(e) => Err(("IOError", format!("Failed to write file '{path}': {e}"))),
            }
        })?;
        Ok(Value::Task(task))
    }
    fn name(&self) -> &str {
        "write_file"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["path".to_string(), "content".to_string()]
    }
}

async fn execute(command: String, args: Vec<String>) -> Outcome {
    let output = tokio::process::Command::new(&command)
        .args(args)
        .stdin(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await;
    match output {
        Ok(output) => Ok(Box::new(move || {
            let text = |bytes| Value::String(String::from_utf8_lossy(bytes).into_owned());
            let exit_code = output.status.code().unwrap_or(-1) as f64;
            Value::Dict(Rc::new(RefCell::new(Map::from([
                ("exit_code".to_string(), Value::Number(exit_code)),
                ("stdout".to_string(), text(&output.stdout)),
                ("stderr".to_string(), text(&output.stderr)),
            ]))))
        })),
        Err(e) => {
            let message = format!("Failed to execute process '{command}': {e}");
            Err(("IOError", message))
        }
    }
}

pub struct Execute;
impl KyroCallable for Execute {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let command = string(i, iter.next(), "Command must be a string.")?;
        let message = "Command arguments must be supplied as a list of strings.";
        let Some(Value::List(list)) = iter.next() else {
            return Err(type_error(i, message));
        };
        let mut args = Vec::new();
        for value in list.borrow().iter() {
            args.push(string(i, Some(value.clone()), message)?);
        }
        let task = i.spawn_outside("execute", execute(command, args))?;
        Ok(Value::Task(task))
    }
    fn name(&self) -> &str {
        "execute"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["command".to_string(), "args".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        (p == "args").then(|| Ok(Value::List(Rc::default())))
    }
}
