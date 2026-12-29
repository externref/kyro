use crate::interpreter::{
    callable::KyroCallable,
    class::KyroClass,
    instance::KyroInstance,
    interpreter::Interpreter,
    runtime_error::RuntimeError,
    value::{Map, Value},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type Result<T, E = RuntimeError> = std::result::Result<T, E>;
pub type Pairs = Vec<(String, String)>;
pub type Param = (&'static str, Option<fn() -> Value>);

type Run<T> = fn(&T, &mut Interpreter, Arguments) -> Result<Value>;

pub struct Native<T: 'static> {
    pub name: &'static str,
    pub params: &'static [Param],
    pub target: T,
    pub run: Run<T>,
}

impl<T> KyroCallable for Native<T> {
    fn arity(&self) -> usize {
        self.params.iter().filter(|(_, d)| d.is_none()).count()
    }
    fn call(&self, i: &mut Interpreter, values: Vec<Value>) -> Result<Value> {
        let arguments = Arguments {
            function: self.name,
            params: self.params,
            values: values.into_iter(),
        };
        (self.run)(&self.target, i, arguments)
    }
    fn name(&self) -> &str {
        self.name
    }
    fn parameter_names(&self) -> Vec<String> {
        self.params
            .iter()
            .map(|(name, _)| name.to_string())
            .collect()
    }
    fn default_value(&self, _i: &mut Interpreter, name: &str) -> Option<Result<Value>> {
        let (_, default) = self.params.iter().find(|(param, _)| *param == name)?;
        default.map(|make| Ok(make()))
    }
    #[cfg(feature = "canvas")]
    fn as_any(&self) -> Option<&dyn std::any::Any> {
        Some(self)
    }
}

pub struct Object(Map);

impl Object {
    pub fn new() -> Self {
        Self(Map::new())
    }

    pub fn field(mut self, name: &str, value: Value) -> Self {
        self.0.insert(name.to_string(), value);
        self
    }

    pub fn method<T: 'static>(
        self,
        name: &'static str,
        params: &'static [Param],
        target: T,
        run: Run<T>,
    ) -> Self {
        let method = Native {
            name,
            params,
            target,
            run,
        };
        self.field(name, Value::Callable(Rc::new(method)))
    }

    pub fn dict(self) -> Value {
        Value::dict(self.0)
    }

    pub fn build(self, class: &str, doc: Option<&str>) -> Value {
        let class = Rc::new(KyroClass {
            name: class.to_string(),
            superclasses: Vec::new(),
            methods: HashMap::new(),
            class_variables: RefCell::new(Map::new()),
            doc: doc.map(str::to_string),
        });
        Value::Instance(KyroInstance::create(class, self.0))
    }
}

pub struct Arguments {
    function: &'static str,
    params: &'static [Param],
    values: std::vec::IntoIter<Value>,
}

impl Arguments {
    pub fn next(&mut self) -> Value {
        self.values.next().unwrap_or(Value::Nil)
    }

    pub fn error(&self, i: &Interpreter, class: &str, expected: &str) -> RuntimeError {
        let index = self.params.len() - self.values.len() - 1;
        let name = self.params[index].0;
        let message = format!(
            "Argument '{name}' to {}() must be {expected}.",
            self.function
        );
        i.raise_error(class, &message, i.current_token())
    }

    pub fn string(&mut self, i: &Interpreter) -> Result<String> {
        match self.next() {
            Value::String(text) => Ok(text),
            _ => Err(self.error(i, "TypeError", "a string")),
        }
    }

    pub fn optional_string(&mut self, i: &Interpreter) -> Result<Option<String>> {
        match self.next() {
            Value::Nil => Ok(None),
            Value::String(text) => Ok(Some(text)),
            _ => Err(self.error(i, "TypeError", "a string or nil")),
        }
    }

    pub fn boolean(&mut self, i: &Interpreter) -> Result<bool> {
        match self.next() {
            Value::Bool(value) => Ok(value),
            _ => Err(self.error(i, "TypeError", "true or false")),
        }
    }

    pub fn integer(&mut self, i: &Interpreter, min: u32, max: u32) -> Result<u32> {
        match self.next() {
            Value::Number(n) if n.fract() == 0.0 && n >= min.into() && n <= max.into() => {
                Ok(n as u32)
            }
            Value::Number(_) => {
                let expected = format!("a whole number from {min} to {max}");
                Err(self.error(i, "ValueError", &expected))
            }
            _ => Err(self.error(i, "TypeError", "a number")),
        }
    }

    #[cfg(feature = "canvas")]
    pub fn float(&mut self, i: &Interpreter) -> Result<f32> {
        match self.next() {
            Value::Number(n) if (n as f32).is_finite() => Ok(n as f32),
            Value::Number(_) => Err(self.error(i, "ValueError", "a finite number")),
            _ => Err(self.error(i, "TypeError", "a number")),
        }
    }

    #[cfg(feature = "canvas")]
    pub fn optional_float(&mut self, i: &Interpreter) -> Result<Option<f32>> {
        if let Some(Value::Nil) = self.values.as_slice().first() {
            self.next();
            return Ok(None);
        }
        self.float(i).map(Some)
    }

    pub fn port(&mut self, i: &Interpreter) -> Result<u16> {
        Ok(self.integer(i, 0, u16::MAX.into())? as u16)
    }

    pub fn milliseconds(&mut self, i: &Interpreter) -> Result<Option<f64>> {
        match self.next() {
            Value::Nil => Ok(None),
            Value::Number(ms) if ms >= 0.0 => Ok(Some(ms)),
            Value::Number(_) => Err(self.error(i, "ValueError", "zero or more")),
            _ => Err(self.error(i, "TypeError", "a number or nil")),
        }
    }

    pub fn data(&mut self, i: &Interpreter) -> Result<Data> {
        let expected = "a string or a list of bytes from 0 to 255";
        match self.next() {
            Value::String(text) => Ok(Data::Text(text)),
            Value::List(list) => list
                .borrow()
                .iter()
                .map(|value| match value {
                    Value::Number(n) if n.fract() == 0.0 && (0.0..=255.0).contains(n) => {
                        Ok(*n as u8)
                    }
                    _ => Err(self.error(i, "TypeError", expected)),
                })
                .collect::<Result<_>>()
                .map(Data::Bytes),
            _ => Err(self.error(i, "TypeError", expected)),
        }
    }

    pub fn optional_data(&mut self, i: &Interpreter) -> Result<Option<Data>> {
        if let Some(Value::Nil) = self.values.as_slice().first() {
            self.next();
            return Ok(None);
        }
        self.data(i).map(Some)
    }

    pub fn pairs(&mut self, i: &mut Interpreter) -> Result<Pairs> {
        let expected = "a dictionary or a list of [name, value] pairs";
        let mut entries: Vec<(String, Value)> = match self.next() {
            Value::Nil => Vec::new(),
            Value::Dict(dict) => {
                let dict = dict.borrow();
                dict.iter().map(|(k, v)| (k.clone(), v.clone())).collect()
            }
            Value::List(list) => {
                let mut entries = Vec::new();
                for value in list.borrow().iter() {
                    match value {
                        Value::List(pair) => match pair.borrow().as_slice() {
                            [Value::String(name), value] => {
                                entries.push((name.clone(), value.clone()));
                            }
                            _ => return Err(self.error(i, "TypeError", expected)),
                        },
                        _ => return Err(self.error(i, "TypeError", expected)),
                    }
                }
                entries
            }
            _ => return Err(self.error(i, "TypeError", expected)),
        };

        let mut pairs = Vec::new();
        for (name, value) in entries.drain(..) {
            let values = match &value {
                Value::Nil => continue,
                Value::List(values) => values.borrow().clone(),
                _ => vec![value],
            };
            for value in values {
                pairs.push((name.clone(), i.stringify(&value)));
            }
        }
        Ok(pairs)
    }
}

pub enum Data {
    Text(String),
    Bytes(Vec<u8>),
}

impl Data {
    pub fn into_bytes(self) -> Vec<u8> {
        match self {
            Data::Text(text) => text.into_bytes(),
            Data::Bytes(bytes) => bytes,
        }
    }
}

pub fn byte_list(bytes: &[u8]) -> Value {
    Value::list(bytes.iter().map(|&b| Value::Number(b.into())).collect())
}

pub fn pair_list<'a>(pairs: impl Iterator<Item = (&'a str, String)>) -> Value {
    let pair = |(name, value): (&str, String)| {
        Value::list(vec![Value::String(name.to_string()), Value::String(value)])
    };
    Value::list(pairs.map(pair).collect())
}
