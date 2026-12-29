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
    rc::Rc,
    time::{SystemTime, UNIX_EPOCH},
};

pub fn get_module() -> Value {
    let class = Rc::new(KyroClass {
        name: "time".to_string(),
        superclasses: Vec::new(),
        class_variables: RefCell::new(Map::new()),
        methods: HashMap::new(),
        doc: Some(
            "This module contains functions for working with time, benchmarks, and date values."
                .to_string(),
        ),
    });

    let mut fields = Map::new();
    fields.insert(
        "__name__".to_string(),
        Value::String("std:time".to_string()),
    );
    fields.insert("clock".to_string(), Value::Callable(Rc::new(Clock)));
    fields.insert("clock_ms".to_string(), Value::Callable(Rc::new(ClockMs)));
    fields.insert("now".to_string(), Value::Callable(Rc::new(Now)));
    fields.insert("format".to_string(), Value::Callable(Rc::new(Format)));
    fields.insert("sleep".to_string(), Value::Callable(Rc::new(Sleep)));
    fields.insert(
        "is_leap_year".to_string(),
        Value::Callable(Rc::new(IsLeapYear)),
    );
    fields.insert(
        "time_execution".to_string(),
        Value::Callable(Rc::new(TimeExecution)),
    );

    let instance = KyroInstance { class, fields };
    Value::Instance(Rc::new(RefCell::new(instance)))
}

pub struct Clock;
impl KyroCallable for Clock {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        Ok(Value::Number(now.as_secs_f64()))
    }
    fn name(&self) -> &str {
        "clock"
    }
}

pub struct ClockMs;
impl KyroCallable for ClockMs {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        Ok(Value::Number(now.as_millis() as f64))
    }
    fn name(&self) -> &str {
        "clock_ms"
    }
}

pub struct Now;
impl KyroCallable for Now {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let dt = get_datetime_components(timestamp);

        let mut map = Map::new();
        map.insert("year".to_string(), Value::Number(dt.year as f64));
        map.insert("month".to_string(), Value::Number(dt.month as f64));
        map.insert("day".to_string(), Value::Number(dt.day as f64));
        map.insert("hour".to_string(), Value::Number(dt.hour as f64));
        map.insert("minute".to_string(), Value::Number(dt.minute as f64));
        map.insert("second".to_string(), Value::Number(dt.second as f64));

        Ok(Value::dict(map))
    }
    fn name(&self) -> &str {
        "now"
    }
}

pub struct Format;
impl KyroCallable for Format {
    fn arity(&self) -> usize {
        0
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut args_iter = arguments.into_iter();
        let first_arg = args_iter.next().unwrap_or(Value::Number(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs_f64(),
        ));
        let second_arg = args_iter
            .next()
            .unwrap_or(Value::String("%Y-%m-%d %H:%M:%S".to_string()));

        let timestamp = match first_arg {
            Value::Number(n) => n as u64,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "First argument to format() must be a numeric timestamp.",
                    interpreter.current_token(),
                ));
            }
        };

        let format_str = match second_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Second argument to format() must be a format string.",
                    interpreter.current_token(),
                ));
            }
        };

        let dt = get_datetime_components(timestamp);

        let mut formatted = format_str;
        formatted = formatted.replace("%Y", &format!("{:04}", dt.year));
        formatted = formatted.replace("%m", &format!("{:02}", dt.month));
        formatted = formatted.replace("%d", &format!("{:02}", dt.day));
        formatted = formatted.replace("%H", &format!("{:02}", dt.hour));
        formatted = formatted.replace("%M", &format!("{:02}", dt.minute));
        formatted = formatted.replace("%S", &format!("{:02}", dt.second));

        Ok(Value::String(formatted))
    }
    fn name(&self) -> &str {
        "format"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["timestamp".to_string(), "format".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "timestamp" {
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_secs_f64();
            Some(Ok(Value::Number(now)))
        } else if p == "format" {
            Some(Ok(Value::String("%Y-%m-%d %H:%M:%S".to_string())))
        } else {
            None
        }
    }
}

pub struct Sleep;
impl KyroCallable for Sleep {
    fn arity(&self) -> usize {
        1
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let first_arg = arguments.into_iter().next().unwrap();
        let ms = match first_arg {
            Value::Number(n) => n,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Argument to sleep() must be a number of milliseconds.",
                    interpreter.current_token(),
                ));
            }
        };

        if ms < 0.0 {
            return Err(interpreter.raise_error(
                "ValueError",
                "Sleep duration cannot be negative.",
                interpreter.current_token(),
            ));
        }

        std::thread::sleep(std::time::Duration::from_millis(ms as u64));
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "sleep"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["ms".to_string()]
    }
}

pub struct IsLeapYear;
impl KyroCallable for IsLeapYear {
    fn arity(&self) -> usize {
        1
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let year = match arguments.into_iter().next().unwrap() {
            Value::Number(n) => n as i32,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Year must be a number.",
                    interpreter.current_token(),
                ));
            }
        };
        let is_leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        Ok(Value::Bool(is_leap))
    }
    fn name(&self) -> &str {
        "is_leap_year"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["year".to_string()]
    }
}

pub struct TimeExecution;
impl KyroCallable for TimeExecution {
    fn arity(&self) -> usize {
        1
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let func = match arguments.into_iter().next().unwrap() {
            Value::Callable(c) => c,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Argument to time_execution() must be a callable function.",
                    interpreter.current_token(),
                ));
            }
        };

        let t0 = SystemTime::now();
        func.call(interpreter, Vec::new())?;
        let elapsed_ms = t0.elapsed().unwrap().as_secs_f64() * 1000.0;

        Ok(Value::Number(elapsed_ms))
    }
    fn name(&self) -> &str {
        "time_execution"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["func".to_string()]
    }
}

struct DateTimeComponents {
    year: i32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

fn get_datetime_components(timestamp: u64) -> DateTimeComponents {
    let remaining_seconds = (timestamp % 86400) as u32;
    let hour = remaining_seconds / 3600;
    let minute = (remaining_seconds % 3600) / 60;
    let second = remaining_seconds % 60;

    let days = (timestamp / 86400) as i64;
    let (year, month, day) = civil_from_days(days);

    DateTimeComponents {
        year,
        month,
        day,
        hour,
        minute,
        second,
    }
}

fn civil_from_days(mut days: i64) -> (i32, u32, u32) {
    days += 719468;
    let era = (if days >= 0 { days } else { days - 146096 }) / 146097;
    let doe = (days - era * 146097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146097) / 365;
    let y = (yoe as i32) + (era as i32) * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + (if m <= 2 { 1 } else { 0 });
    (year, m, d)
}
