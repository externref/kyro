use crate::interpreter::{
    function::KyroFunction,
    value::{Map, Value},
};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub struct KyroClass {
    pub name: String,
    pub superclasses: Vec<Rc<KyroClass>>,
    pub methods: HashMap<String, KyroFunction>,
    pub class_variables: RefCell<Map>,
    pub doc: Option<String>,
}

pub enum Member {
    Method(KyroFunction),
    Variable(Value),
}

// class wrapper representing a container for methods and variables,
// TODO: implement better doc style
impl KyroClass {
    pub fn find_member(&self, name: &str) -> Option<Member> {
        if let Some(method) = self.methods.get(name) {
            return Some(Member::Method(method.clone()));
        }
        if let Some(value) = self.class_variables.borrow().get(name) {
            return Some(Member::Variable(value.clone()));
        }
        self.superclasses
            .iter()
            .find_map(|superclass| superclass.find_member(name))
    }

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
