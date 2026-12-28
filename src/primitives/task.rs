use crate::{
    interpreter::{
        callable::KyroCallable,
        gc::{Node, Visit},
        interpreter::Interpreter,
        runtime_error::RuntimeError,
        task::Task,
        value::Value,
    },
    parser::tokens::Token,
};
use std::rc::Rc;

pub fn get_task_method(
    interpreter: &Interpreter,
    task: Rc<Task>,
    name: &Token,
) -> Result<Value, RuntimeError> {
    match name.lexeme.as_str() {
        "is_done" => Ok(Value::Callable(Rc::new(IsDoneFn { task }))),
        "cancel" => Ok(Value::Callable(Rc::new(CancelFn { task }))),
        _ => Err(interpreter.raise_error(
            "AttributeError",
            &format!("Undefined method '{}' on task.", name.lexeme),
            name.clone(),
        )),
    }
}

pub struct IsDoneFn {
    pub task: Rc<Task>,
}
impl KyroCallable for IsDoneFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Task(self.task.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, _i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Bool(self.task.is_done()))
    }
    fn name(&self) -> &str {
        "is_done"
    }
}

pub struct CancelFn {
    pub task: Rc<Task>,
}
impl KyroCallable for CancelFn {
    fn trace(&self, visit: &mut Visit) {
        visit(Node::Task(self.task.clone()));
    }
    fn arity(&self) -> usize {
        0
    }
    fn call(&self, i: &mut Interpreter, _a: Vec<Value>) -> Result<Value, RuntimeError> {
        Ok(Value::Bool(i.cancel(&self.task)))
    }
    fn name(&self) -> &str {
        "cancel"
    }
}
