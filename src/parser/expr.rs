use crate::parser::{
    stmt::{Parameter, Stmt},
    tokens::{Literal, Token},
};

#[derive(Debug, Clone)]
pub enum Argument {
    Positional(Expr),
    Keyword { name: Token, value: Expr },
}

#[derive(Debug, Clone)]
pub enum Expr {
    Assign {
        name: Token,
        value: Box<Expr>,
    },
    MultiAssign {
        targets: Vec<Expr>,
        values: Vec<Expr>,
    },
    Binary {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
    },
    Await {
        keyword: Token,
        value: Box<Expr>,
    },
    Unary {
        operator: Token,
        right: Box<Expr>,
    },
    Logical {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
    },
    Ternary {
        condition: Box<Expr>,
        then_branch: Box<Expr>,
        else_branch: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        paren: Token,
        arguments: Vec<Argument>,
    },
    Grouping(Box<Expr>),
    Literal(Literal),
    Variable {
        name: Token,
    },
    Get {
        object: Box<Expr>,
        name: Token,
    },
    Set {
        object: Box<Expr>,
        name: Token,
        value: Box<Expr>,
    },
    This {
        keyword: Token,
    },
    Super {
        keyword: Token,
        method: Token,
    },
    List {
        elements: Vec<Expr>,
    },
    ListComprehension {
        element: Box<Expr>,
        var_name: Token,
        collection: Box<Expr>,
        guard: Option<Box<Expr>>,
    },
    Dict {
        entries: Vec<(Expr, Expr)>,
    },
    Subscript {
        object: Box<Expr>,
        index: Box<Expr>,
        paren: Token,
    },
    SubscriptAssign {
        object: Box<Expr>,
        index: Box<Expr>,
        value: Box<Expr>,
        paren: Token,
    },
    Slice {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
    },
    Interpolate {
        parts: Vec<Expr>,
    },
    Lambda {
        params: Vec<Parameter>,
        body: Vec<Stmt>,
        is_async: bool,
    },
}
