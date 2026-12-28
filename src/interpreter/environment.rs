use super::{
    gc::{Node, Visit},
    value::{Map, Value},
};
use std::{cell::RefCell, rc::Rc};

pub type EnvRef = Rc<RefCell<Environment>>;

pub struct Environment {
    values: Map,
    enclosing: Option<EnvRef>,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            values: Map::new(),
            enclosing: None,
        }
    }
}

impl Environment {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_values(&self) -> Map {
        self.values.clone()
    }

    pub fn from_enclosing(enclosing: EnvRef) -> Self {
        Self {
            values: Map::new(),
            enclosing: Some(enclosing),
        }
    }

    pub fn trace(&self, visit: &mut Visit) {
        self.values.values().for_each(|value| value.trace(visit));
        if let Some(enclosing) = &self.enclosing {
            visit(Node::Environment(enclosing.clone()));
        }
    }

    pub fn define(&mut self, name: String, value: Value) {
        self.values.insert(name, value);
    }

    pub fn get(&self, name: &str) -> Option<Value> {
        self.values
            .get(name)
            .cloned()
            .or_else(|| self.enclosing.as_ref()?.borrow().get(name))
    }

    pub fn assign(&mut self, name: &str, value: Value) -> bool {
        if let Some(val) = self.values.get_mut(name) {
            *val = value;
            true
        } else if let Some(parent) = &self.enclosing {
            parent.borrow_mut().assign(name, value)
        } else {
            false
        }
    }
}
