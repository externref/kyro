use crate::{
    interpreter::{
        callable::KyroCallable, interpreter::Interpreter, runtime_error::RuntimeError, value::Value,
    },
    parser::tokens::Token,
};
use std::{cell::RefCell, rc::Rc};

pub fn get_list_method(list: Rc<RefCell<Vec<Value>>>, name: &Token) -> Result<Value, RuntimeError> {
    match name.lexeme.as_str() {
        "len" => Ok(Value::Callable(Rc::new(LenFn { list }))),
        "push" => Ok(Value::Callable(Rc::new(PushFn { list }))),
        "pop" => Ok(Value::Callable(Rc::new(PopFn { list }))),
        "clear" => Ok(Value::Callable(Rc::new(ClearFn { list }))),
        "remove" => Ok(Value::Callable(Rc::new(RemoveFn { list }))),
        "join" => Ok(Value::Callable(Rc::new(JoinFn { list }))),
        "map" => Ok(Value::Callable(Rc::new(MapFn { list }))),
        "filter" => Ok(Value::Callable(Rc::new(FilterFn { list }))),
        "contains" => Ok(Value::Callable(Rc::new(ContainsFn { list }))),
        "index_of" => Ok(Value::Callable(Rc::new(IndexOfFn { list }))),
        "insert" => Ok(Value::Callable(Rc::new(InsertFn { list }))),
        "slice" => Ok(Value::Callable(Rc::new(SliceFn { list }))),
        "reverse" => Ok(Value::Callable(Rc::new(ReverseFn { list }))),
        "sort" => Ok(Value::Callable(Rc::new(SortFn { list }))),
        _ => Err(RuntimeError::Error {
            token: name.clone(),
            value: Value::String(format!("Undefined method '{}' on list.", name.lexeme)),
        }),
    }
}

pub struct LenFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for LenFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.list.borrow().len() as f64))
    }
    fn name(&self) -> &str {
        "len"
    }
}

pub struct PushFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for PushFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let first_arg = a.into_iter().next().unwrap();
        self.list.borrow_mut().push(first_arg);
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "push"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}

pub struct PopFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for PopFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(self.list.borrow_mut().pop().unwrap_or(Value::Nil))
    }
    fn name(&self) -> &str {
        "pop"
    }
}

pub struct ClearFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for ClearFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        self.list.borrow_mut().clear();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "clear"
    }
}

pub struct RemoveFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for RemoveFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let idx = match a.into_iter().next().unwrap() {
            Value::Number(n) => n as usize,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "List index must be a number.",
                    i.current_token.clone(),
                ));
            }
        };
        let mut borrowed = self.list.borrow_mut();
        if idx >= borrowed.len() {
            return Err(i.raise_error(
                "IndexError",
                "List index out of bounds.",
                i.current_token.clone(),
            ));
        }
        Ok(borrowed.remove(idx))
    }
    fn name(&self) -> &str {
        "remove"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["index".to_string()]
    }
}

pub struct JoinFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for JoinFn {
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
        let sep = match first_arg {
            Value::String(s) => s,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Separator must be a string.",
                    interpreter.current_token.clone(),
                ));
            }
        };
        let borrowed = self.list.borrow();
        let parts: Vec<String> = borrowed
            .iter()
            .map(|val| interpreter.stringify(val))
            .collect();
        Ok(Value::String(parts.join(&sep)))
    }
    fn name(&self) -> &str {
        "join"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["separator".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        if p == "separator" {
            Some(Ok(Value::String("".to_string())))
        } else {
            None
        }
    }
}

pub struct MapFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for MapFn {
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
                    "Argument to map() must be a function.",
                    interpreter.current_token.clone(),
                ));
            }
        };
        let elements = self.list.borrow().clone();
        let mut result = Vec::new();
        for item in elements {
            result.push(func.call(interpreter, vec![item])?);
        }
        Ok(Value::List(Rc::new(RefCell::new(result))))
    }
    fn name(&self) -> &str {
        "map"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["func".to_string()]
    }
}

pub struct FilterFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for FilterFn {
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
                    "Argument to filter() must be a function.",
                    interpreter.current_token.clone(),
                ));
            }
        };
        let elements = self.list.borrow().clone();
        let mut result = Vec::new();
        for item in elements {
            let keep = func.call(interpreter, vec![item.clone()])?;
            match keep {
                Value::Nil | Value::Bool(false) => {}
                _ => result.push(item),
            }
        }
        Ok(Value::List(Rc::new(RefCell::new(result))))
    }
    fn name(&self) -> &str {
        "filter"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["func".to_string()]
    }
}

pub struct ContainsFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for ContainsFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, arguments: Vec<Value>) -> Result<Value, RuntimeError> {
        let target = arguments.into_iter().next().unwrap();
        let borrowed = self.list.borrow();
        for item in borrowed.iter() {
            if item.to_string() == target.to_string() {
                return Ok(Value::Bool(true));
            }
        }
        Ok(Value::Bool(false))
    }
    fn name(&self) -> &str {
        "contains"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}

pub struct IndexOfFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for IndexOfFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, arguments: Vec<Value>) -> Result<Value, RuntimeError> {
        let target = arguments.into_iter().next().unwrap();
        let borrowed = self.list.borrow();
        for (i, item) in borrowed.iter().enumerate() {
            if item.to_string() == target.to_string() {
                return Ok(Value::Number(i as f64));
            }
        }
        Ok(Value::Number(-1.0))
    }
    fn name(&self) -> &str {
        "index_of"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["value".to_string()]
    }
}

pub struct InsertFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for InsertFn {
    fn arity(&self) -> usize {
        2
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut iter = arguments.into_iter();
        let idx = match iter.next().unwrap() {
            Value::Number(n) => n as usize,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Insert index must be a number.",
                    interpreter.current_token.clone(),
                ));
            }
        };
        let val = iter.next().unwrap();
        let mut borrowed = self.list.borrow_mut();
        if idx > borrowed.len() {
            return Err(interpreter.raise_error(
                "IndexError",
                "Insert index out of bounds.",
                interpreter.current_token.clone(),
            ));
        }
        borrowed.insert(idx, val);
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "insert"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["index".to_string(), "value".to_string()]
    }
}

pub struct SliceFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for SliceFn {
    fn arity(&self) -> usize {
        1
    }
    fn call(
        &self,
        interpreter: &mut Interpreter,
        arguments: Vec<Value>,
    ) -> Result<Value, RuntimeError> {
        let mut iter = arguments.into_iter();
        let start = match iter.next().unwrap() {
            Value::Number(n) => n as usize,
            _ => {
                return Err(interpreter.raise_error(
                    "TypeError",
                    "Start index must be a number.",
                    interpreter.current_token.clone(),
                ));
            }
        };
        let borrowed = self.list.borrow();
        let end = match iter.next() {
            Some(Value::Number(n)) => n as usize,
            _ => borrowed.len(),
        };
        if start > end || end > borrowed.len() {
            return Err(interpreter.raise_error(
                "IndexError",
                "List slice out of bounds.",
                interpreter.current_token.clone(),
            ));
        }
        Ok(Value::List(Rc::new(RefCell::new(
            borrowed[start..end].to_vec(),
        ))))
    }
    fn name(&self) -> &str {
        "slice"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["start".to_string(), "end".to_string()]
    }
}

pub struct ReverseFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for ReverseFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        self.list.borrow_mut().reverse();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "reverse"
    }
}

pub struct SortFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for SortFn {
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        self.list
            .borrow_mut()
            .sort_by(|a, b| a.to_string().cmp(&b.to_string()));
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "sort"
    }
}
