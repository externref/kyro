use crate::interpreter::{callable::KyroCallable, class::KyroClass, instance::KyroInstance};
use std::{cell::RefCell, collections::HashMap, fmt, rc::Rc};

#[derive(Clone)]
pub enum Value {
    Number(f64),
    String(String),
    Bool(bool),
    Nil,
    Callable(Rc<dyn KyroCallable>),
    Class(Rc<KyroClass>),
    Instance(Rc<RefCell<KyroInstance>>),
    List(Rc<RefCell<Vec<Value>>>),
    Dict(Rc<RefCell<HashMap<String, Value>>>),
    Slice {
        start: Option<f64>,
        end: Option<f64>,
        step: Option<f64>,
    },
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{n}"),
            Value::String(s) => write!(f, "{s}"),
            Value::Bool(b) => write!(f, "{b}"),
            Value::Nil => write!(f, "nil"),
            Value::Callable(callable) => write!(f, "<fn {}>", callable.name()),
            Value::Class(class) => write!(f, "<class {}>", class.name),
            Value::Instance(instance) => {
                let inst = instance.borrow();
                write!(f, "<instance {} {{", inst.class.name)?;
                for (i, (k, v)) in inst.fields.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{k}: {v}")?;
                }
                write!(f, "}}>")
            }
            Value::List(list) => {
                write!(f, "[")?;
                let borrowed = list.borrow();
                for (i, v) in borrowed.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{v}")?;
                }
                write!(f, "]")
            }
            Value::Dict(dict) => {
                write!(f, "{{")?;
                let borrowed = dict.borrow();
                for (i, (k, v)) in borrowed.iter().enumerate() {
                    if i > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "\"{k}\": {v}")?;
                }
                write!(f, "}}")
            }
            Value::Slice { start, end, step } => {
                write!(f, "slice({:?}, {:?}, {:?})", start, end, step)
            }
        }
    }
}
