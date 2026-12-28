use crate::{
    interpreter::{
        callable::KyroCallable,
        gc::{Node, Visit},
        interpreter::{Interpreter, find_operator, is_equal, is_truthy},
        runtime_error::RuntimeError,
        value::Value,
    },
    parser::tokens::Token,
};
use std::{cell::RefCell, cmp::Ordering, collections::HashSet, rc::Rc};

pub fn get_list_method(
    interpreter: &Interpreter,
    list: Rc<RefCell<Vec<Value>>>,
    name: &Token,
) -> Result<Value, RuntimeError> {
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
        _ => Err(interpreter.raise_error(
            "AttributeError",
            &format!("Undefined method '{}' on list.", name.lexeme),
            name.clone(),
        )),
    }
}

pub struct LenFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for LenFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    i.current_token(),
                ));
            }
        };
        let mut borrowed = self.list.borrow_mut();
        if idx >= borrowed.len() {
            return Err(i.raise_error(
                "IndexError",
                "List index out of bounds.",
                i.current_token(),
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    interpreter.current_token(),
                ));
            }
        };
        let elements = self.list.borrow().clone();
        let parts: Vec<String> = elements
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    interpreter.current_token(),
                ));
            }
        };
        let elements = self.list.borrow().clone();
        let mut result = Vec::new();
        for item in elements {
            result.push(func.call(interpreter, vec![item])?);
        }
        Ok(Value::list(result))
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    interpreter.current_token(),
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
        Ok(Value::list(result))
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, arguments: Vec<Value>) -> Result<Value, RuntimeError> {
        let target = arguments.into_iter().next().unwrap();
        let borrowed = self.list.borrow();
        for item in borrowed.iter() {
            if is_equal(item, &target) {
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, arguments: Vec<Value>) -> Result<Value, RuntimeError> {
        let target = arguments.into_iter().next().unwrap();
        let borrowed = self.list.borrow();
        for (i, item) in borrowed.iter().enumerate() {
            if is_equal(item, &target) {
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    interpreter.current_token(),
                ));
            }
        };
        let val = iter.next().unwrap();
        let mut borrowed = self.list.borrow_mut();
        if idx > borrowed.len() {
            return Err(interpreter.raise_error(
                "IndexError",
                "Insert index out of bounds.",
                interpreter.current_token(),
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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
                    interpreter.current_token(),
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
                interpreter.current_token(),
            ));
        }
        Ok(Value::list(borrowed[start..end].to_vec()))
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
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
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

fn compare(a: &Value, b: &Value, compared: &mut HashSet<(*const (), *const ())>) -> Ordering {
    let rank = |value: &Value| match value {
        Value::Number(_) => 0,
        Value::List(_) => 2,
        Value::Dict(_) | Value::Instance(_) => 3,
        _ => 1,
    };
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a
            .partial_cmp(b)
            .unwrap_or_else(|| a.is_nan().cmp(&b.is_nan())),
        (Value::String(a), Value::String(b)) => a.cmp(b),
        (Value::List(a), Value::List(b)) => {
            if !compared.insert((Rc::as_ptr(a).cast(), Rc::as_ptr(b).cast())) {
                return Ordering::Equal;
            }
            let (a, b) = (a.borrow(), b.borrow());
            a.iter()
                .zip(b.iter())
                .map(|(a, b)| compare(a, b, compared))
                .find(|order| order.is_ne())
                .unwrap_or_else(|| a.len().cmp(&b.len()))
        }
        (Value::Dict(_) | Value::Instance(_), Value::Dict(_) | Value::Instance(_)) => {
            Ordering::Equal
        }
        _ => rank(a)
            .cmp(&rank(b))
            .then_with(|| a.to_string().cmp(&b.to_string())),
    }
}

fn sort_instances(
    interpreter: &mut Interpreter,
    mut values: Vec<Value>,
) -> Result<Vec<Value>, RuntimeError> {
    if values.len() < 2 {
        return Ok(values);
    }
    let right = values.split_off(values.len() / 2);
    let mut left = sort_instances(interpreter, values)?.into_iter().peekable();
    let mut right = sort_instances(interpreter, right)?.into_iter().peekable();

    let mut merged = Vec::with_capacity(left.len() + right.len());
    while let (Some(a), Some(b)) = (left.peek(), right.peek()) {
        let is_less = match find_operator(b, "__lt__") {
            Some(method) => is_truthy(&method.call(interpreter, vec![a.clone()])?),
            None => false,
        };
        let next = if is_less { &mut right } else { &mut left };
        merged.extend(next.next());
    }
    merged.extend(left);
    merged.extend(right);
    Ok(merged)
}

pub struct SortFn {
    pub list: Rc<RefCell<Vec<Value>>>,
}
impl KyroCallable for SortFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::List(self.list.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, interpreter: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut sorted = self.list.borrow().clone();
        if sorted.iter().all(|v| find_operator(v, "__lt__").is_some()) {
            sorted = sort_instances(interpreter, sorted)?;
        } else {
            sorted.sort_by(|a, b| compare(a, b, &mut HashSet::new()));
        }
        *self.list.borrow_mut() = sorted;
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "sort"
    }
}
