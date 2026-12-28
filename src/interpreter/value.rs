use crate::interpreter::{
    callable::KyroCallable, class::KyroClass, instance::KyroInstance, task::Task,
};
use indexmap::IndexMap;
use std::{cell::RefCell, fmt, rc::Rc};

pub type Map = IndexMap<String, Value>;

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
    Dict(Rc<RefCell<Map>>),
    Slice(Box<Slice>),
    Task(Rc<Task>),
    Undefined,
}

#[derive(Clone)]
pub struct Slice {
    pub start: Option<f64>,
    pub end: Option<f64>,
    pub step: Option<f64>,
}

thread_local! {
    static DISPLAYING: RefCell<Vec<*const ()>> = const { RefCell::new(Vec::new()) };
}

fn display_content(
    f: &mut fmt::Formatter<'_>,
    container: *const (),
    content: impl FnOnce(&mut fmt::Formatter<'_>) -> fmt::Result,
) -> fmt::Result {
    if DISPLAYING.with_borrow(|active| active.contains(&container)) {
        return write!(f, "...");
    }
    DISPLAYING.with_borrow_mut(|active| active.push(container));
    let result = content(f);
    DISPLAYING.with_borrow_mut(|active| active.pop());
    result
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
                display_content(f, Rc::as_ptr(instance).cast(), |f| {
                    for (i, (k, v)) in inst.fields.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "{k}: {v}")?;
                    }
                    Ok(())
                })?;
                write!(f, "}}>")
            }
            Value::List(list) => {
                write!(f, "[")?;
                let borrowed = list.borrow();
                display_content(f, Rc::as_ptr(list).cast(), |f| {
                    for (i, v) in borrowed.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "{v}")?;
                    }
                    Ok(())
                })?;
                write!(f, "]")
            }
            Value::Dict(dict) => {
                write!(f, "{{")?;
                let borrowed = dict.borrow();
                display_content(f, Rc::as_ptr(dict).cast(), |f| {
                    for (i, (k, v)) in borrowed.iter().enumerate() {
                        if i > 0 {
                            write!(f, ", ")?;
                        }
                        write!(f, "\"{k}\": {v}")?;
                    }
                    Ok(())
                })?;
                write!(f, "}}")
            }
            Value::Slice(slice) => {
                let Slice { start, end, step } = slice.as_ref();
                write!(f, "slice({:?}, {:?}, {:?})", start, end, step)
            }
            Value::Task(task) => write!(f, "<task {}>", task.name),
            Value::Undefined => write!(f, "undefined"),
        }
    }
}
