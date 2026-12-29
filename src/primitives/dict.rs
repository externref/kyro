use crate::{
    interpreter::{
        callable::KyroCallable,
        gc::{Node, Visit},
        interpreter::Interpreter,
        runtime_error::RuntimeError,
        value::{Map, Value},
    },
    parser::tokens::Token,
};
use std::{cell::RefCell, rc::Rc};

pub fn get_dict_method(
    interpreter: &Interpreter,
    dict: Rc<RefCell<Map>>,
    name: &Token,
) -> Result<Value, RuntimeError> {
    match name.lexeme.as_str() {
        "len" => Ok(Value::Callable(Rc::new(LenFn { dict }))),
        "keys" => Ok(Value::Callable(Rc::new(KeysFn { dict }))),
        "values" => Ok(Value::Callable(Rc::new(ValuesFn { dict }))),
        "clear" => Ok(Value::Callable(Rc::new(ClearFn { dict }))),
        "remove" => Ok(Value::Callable(Rc::new(RemoveFn { dict }))),
        "get" => Ok(Value::Callable(Rc::new(GetFn { dict }))),
        "has_key" => Ok(Value::Callable(Rc::new(HasKeyFn { dict }))),
        "entries" => Ok(Value::Callable(Rc::new(EntriesFn { dict }))),
        "merge" => Ok(Value::Callable(Rc::new(MergeFn { dict }))),
        _ => Err(interpreter.raise_error(
            "AttributeError",
            &format!("Undefined method '{}' on dictionary.", name.lexeme),
            name.clone(),
        )),
    }
}

pub struct LenFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for LenFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Number(self.dict.borrow().len() as f64))
    }
    fn name(&self) -> &str {
        "len"
    }
}

pub struct KeysFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for KeysFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let keys_list: Vec<Value> = self
            .dict
            .borrow()
            .keys()
            .map(|k| Value::String(k.clone()))
            .collect();
        Ok(Value::list(keys_list))
    }
    fn name(&self) -> &str {
        "keys"
    }
}

pub struct ValuesFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for ValuesFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let vals_list: Vec<Value> = self.dict.borrow().values().cloned().collect();
        Ok(Value::list(vals_list))
    }
    fn name(&self) -> &str {
        "values"
    }
}

pub struct ClearFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for ClearFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        self.dict.borrow_mut().clear();
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "clear"
    }
}

pub struct RemoveFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for RemoveFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let key = a.into_iter().next().unwrap().to_string();
        Ok(self
            .dict
            .borrow_mut()
            .shift_remove(&key)
            .unwrap_or(Value::Nil))
    }
    fn name(&self) -> &str {
        "remove"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["key".to_string()]
    }
}

pub struct GetFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for GetFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut iter = a.into_iter();
        let key = iter.next().unwrap().to_string();
        let default_val = iter.next().unwrap_or(Value::Nil);
        Ok(self.dict.borrow().get(&key).cloned().unwrap_or(default_val))
    }
    fn name(&self) -> &str {
        "get"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["key".to_string(), "default".to_string()]
    }
    fn default_value(&self, _i: &mut Interpreter, p: &str) -> Option<Result<Value, RuntimeError>> {
        (p == "default").then_some(Ok(Value::Nil))
    }
}

pub struct HasKeyFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for HasKeyFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, _i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let key = a.into_iter().next().unwrap().to_string();
        Ok(Value::Bool(self.dict.borrow().contains_key(&key)))
    }
    fn name(&self) -> &str {
        "has_key"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["key".to_string()]
    }
}

pub struct EntriesFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for EntriesFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        let mut entries = Vec::new();
        for (k, v) in self.dict.borrow().iter() {
            let pair = vec![Value::String(k.clone()), v.clone()];
            entries.push(Value::list(pair));
        }
        Ok(Value::list(entries))
    }
    fn name(&self) -> &str {
        "entries"
    }
}

pub struct MergeFn {
    pub dict: Rc<RefCell<Map>>,
}
impl KyroCallable for MergeFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Dict(self.dict.clone()));
    }
    fn arity(&self) -> usize {
        1
    }
    fn call(&self, i: &mut Interpreter, a: Vec<Value>) -> Result<Value, RuntimeError> {
        let other = match a.into_iter().next().unwrap() {
            Value::Dict(d) => d,
            _ => {
                return Err(i.raise_error(
                    "TypeError",
                    "Argument to merge() must be a dictionary.",
                    i.current_token(),
                ));
            }
        };
        let entries = other.borrow().clone();
        self.dict.borrow_mut().extend(entries);
        Ok(Value::Nil)
    }
    fn name(&self) -> &str {
        "merge"
    }
    fn parameter_names(&self) -> Vec<String> {
        vec!["other".to_string()]
    }
}
