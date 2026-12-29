use crate::parser::{expr::Expr, tokens::Position};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Site {
    pub file: Rc<str>,
    pub symbol: usize,
}

#[derive(Clone, Debug)]
pub enum Type {
    Unknown,
    Nil,
    Bool,
    Number,
    String,
    Dict,
    List(Box<Type>),
    Task(Box<Type>),
    File(Rc<str>),
    Native(&'static str),
    Class(Site),
    Instance(Site),
    Object(String),
    Function(Rc<Function>),
}

impl Type {
    pub fn list(element: Type) -> Self {
        Self::List(Box::new(element))
    }

    pub fn is_unknown(&self) -> bool {
        matches!(self, Self::Unknown | Self::Nil)
    }
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub default: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Returns {
    Known(Type),
    Values(Vec<Expr>),
}

#[derive(Clone, Debug)]
pub struct Function {
    pub name: String,
    pub params: Vec<Param>,
    pub doc: Option<String>,
    pub returns: Returns,
    pub is_async: bool,
    pub is_property: bool,
    pub file: Rc<str>,
    pub position: Option<Position>,
}

impl Default for Function {
    fn default() -> Self {
        Self {
            name: String::new(),
            params: Vec::new(),
            doc: None,
            returns: Returns::Known(Type::Unknown),
            is_async: false,
            is_property: false,
            file: Rc::from(""),
            position: None,
        }
    }
}

impl Function {
    pub fn labels(&self) -> Vec<String> {
        self.params
            .iter()
            .map(|param| match &param.default {
                Some(default) => format!("{} = {default}", param.name),
                None => param.name.clone(),
            })
            .collect()
    }

    pub fn signature(&self) -> String {
        format!("{}({})", self.name, self.labels().join(", "))
    }
}
