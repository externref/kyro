use crate::interpreter::{function::KyroFunction, value::Value};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub struct KyroClass {
    pub name: String,
    pub superclasses: Vec<Rc<KyroClass>>,
    pub methods: HashMap<String, KyroFunction>,
    pub class_variables: RefCell<HashMap<String, Value>>,
    pub doc: Option<String>,
}
// class wrapper representing a container for methods and variables,
// TODO: implement better doc style
impl KyroClass {
    pub fn find_method(&self, name: &str) -> Option<KyroFunction> {
        if let Some(method) = self.methods.get(name) {
            return Some(method.clone());
        }
        for superclass in &self.superclasses {
            if let Some(method) = superclass.find_method(name) {
                return Some(method);
            }
        }
        None
    }
}
