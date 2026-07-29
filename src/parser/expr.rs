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
        id: usize,
    },
    MultiAssign {
        targets: Vec<Expr>,
        values: Vec<Expr>,
        id: usize,
    },
    Binary {
        left: Box<Expr>,
        operator: Token,
        right: Box<Expr>,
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
        id: usize,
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
        id: usize,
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
        id: usize,
    },
    Super {
        keyword: Token,
        method: Token,
        id: usize,
    },
    List {
        elements: Vec<Expr>,
        id: usize,
    },
    ListComprehension {
        element: Box<Expr>,
        var_name: Token,
        collection: Box<Expr>,
        guard: Option<Box<Expr>>,
        id: usize,
    },
    Dict {
        entries: Vec<(Expr, Expr)>,
        id: usize,
    },
    Subscript {
        object: Box<Expr>,
        index: Box<Expr>,
        paren: Token,
        id: usize,
    },
    SubscriptAssign {
        object: Box<Expr>,
        index: Box<Expr>,
        value: Box<Expr>,
        paren: Token,
        id: usize,
    },
    Slice {
        start: Option<Box<Expr>>,
        end: Option<Box<Expr>>,
        step: Option<Box<Expr>>,
        id: usize,
    },
    Interpolate {
        parts: Vec<Expr>,
        id: usize,
    },
    Lambda {
        params: Vec<Parameter>,
        body: Vec<Stmt>,
        id: usize,
    },
}

pub trait ExprVisitor<T> {
    fn visit_binary(&mut self, left: &Expr, operator: &Token, right: &Expr) -> T;
    fn visit_grouping(&mut self, expr: &Expr) -> T;
    fn visit_literal(&mut self, value: &Literal) -> T;
    fn visit_unary(&mut self, operator: &Token, right: &Expr) -> T;
    fn visit_variable(&mut self, name: &Token, id: usize) -> T;
    fn visit_assign(&mut self, name: &Token, value: &Expr, id: usize) -> T;
    fn visit_multi_assign(&mut self, targets: &[Expr], values: &[Expr], id: usize) -> T;
    fn visit_logical(&mut self, left: &Expr, operator: &Token, right: &Expr) -> T;
    fn visit_ternary(
        &mut self,
        condition: &Expr,
        then_branch: &Expr,
        else_branch: &Expr,
        id: usize,
    ) -> T;
    fn visit_call(&mut self, callee: &Expr, paren: &Token, arguments: &[Argument]) -> T;
    fn visit_get(&mut self, object: &Expr, name: &Token) -> T;
    fn visit_set(&mut self, object: &Expr, name: &Token, value: &Expr) -> T;
    fn visit_this(&mut self, keyword: &Token, id: usize) -> T;
    fn visit_super(&mut self, keyword: &Token, method: &Token, id: usize) -> T;
    fn visit_list(&mut self, elements: &[Expr], id: usize) -> T;
    fn visit_list_comprehension(
        &mut self,
        element: &Expr,
        var_name: &Token,
        collection: &Expr,
        guard: &Option<Box<Expr>>,
        id: usize,
    ) -> T;
    fn visit_dict(&mut self, entries: &[(Expr, Expr)], id: usize) -> T;
    fn visit_subscript(&mut self, object: &Expr, index: &Expr, paren: &Token, id: usize) -> T;
    fn visit_subscript_assign(
        &mut self,
        object: &Expr,
        index: &Expr,
        value: &Expr,
        paren: &Token,
        id: usize,
    ) -> T;
    fn visit_slice(
        &mut self,
        start: &Option<Box<Expr>>,
        end: &Option<Box<Expr>>,
        step: &Option<Box<Expr>>,
        id: usize,
    ) -> T;
    fn visit_interpolate(&mut self, parts: &[Expr], id: usize) -> T;
    fn visit_lambda(&mut self, params: &[Parameter], body: &[Stmt], id: usize) -> T;
}

impl Expr {
    pub fn accept<T, V>(&self, visitor: &mut V) -> T
    where
        V: ExprVisitor<T> + ?Sized,
    {
        match self {
            Expr::Binary {
                left,
                operator,
                right,
            } => visitor.visit_binary(left, operator, right),
            Expr::Grouping(expr) => visitor.visit_grouping(expr),
            Expr::Literal(value) => visitor.visit_literal(value),
            Expr::Unary { operator, right } => visitor.visit_unary(operator, right),
            Expr::Variable { name, id } => visitor.visit_variable(name, *id),
            Expr::Assign { name, value, id } => visitor.visit_assign(name, value, *id),
            Expr::MultiAssign {
                targets,
                values,
                id,
            } => visitor.visit_multi_assign(targets, values, *id),
            Expr::Logical {
                left,
                operator,
                right,
            } => visitor.visit_logical(left, operator, right),
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
                id,
            } => visitor.visit_ternary(condition, then_branch, else_branch, *id),
            Expr::Call {
                callee,
                paren,
                arguments,
            } => visitor.visit_call(callee, paren, arguments),
            Expr::Get { object, name } => visitor.visit_get(object, name),
            Expr::Set {
                object,
                name,
                value,
            } => visitor.visit_set(object, name, value),
            Expr::This { keyword, id } => visitor.visit_this(keyword, *id),
            Expr::Super {
                keyword,
                method,
                id,
            } => visitor.visit_super(keyword, method, *id),
            Expr::List { elements, id } => visitor.visit_list(elements, *id),
            Expr::ListComprehension {
                element,
                var_name,
                collection,
                guard,
                id,
            } => visitor.visit_list_comprehension(element, var_name, collection, guard, *id),
            Expr::Dict { entries, id } => visitor.visit_dict(entries, *id),
            Expr::Subscript {
                object,
                index,
                paren,
                id,
            } => visitor.visit_subscript(object, index, paren, *id),
            Expr::SubscriptAssign {
                object,
                index,
                value,
                paren,
                id,
            } => visitor.visit_subscript_assign(object, index, value, paren, *id),
            Expr::Slice {
                start,
                end,
                step,
                id,
            } => visitor.visit_slice(start, end, step, *id),
            Expr::Interpolate { parts, id } => visitor.visit_interpolate(parts, *id),
            Expr::Lambda { params, body, id } => visitor.visit_lambda(params, body, *id),
        }
    }
}
