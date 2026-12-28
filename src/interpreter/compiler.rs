use crate::{
    interpreter::{
        chunk::{BinaryOp, ClassSpec, DefaultValue, MethodCall, Op, Param, Proto, UpvalueSource},
        value::Value,
    },
    parser::{
        expr::{Argument, Expr},
        stmt::{Parameter, Stmt},
        tokens::{Literal, Token, TokenType},
    },
};
use std::{collections::HashMap, rc::Rc};

const SUPER: &str = "super";
const SELF: &str = "self";

#[derive(Clone, Copy, PartialEq)]
enum FunctionKind {
    Script,
    Function,
    Method,
    Initializer,
}

struct Local {
    name: String,
    slot: u32,
    ready: bool,
    implicit: bool,
}

struct Scope {
    locals: Vec<Local>,
    reserved: HashMap<String, u32>,
    first_slot: u32,
}

struct Loop {
    breaks: Vec<usize>,
    continues: Vec<usize>,
    handlers: usize,
}

struct FunctionState {
    proto: Proto,
    kind: FunctionKind,
    scopes: Vec<Scope>,
    loops: Vec<Loop>,
    handlers: usize,
    last_captured: Option<u32>,
    undeclared: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq)]
enum FunctionStyle {
    Plain,
    Property,
    Async,
}

impl FunctionStyle {
    fn new(is_property: bool, is_async: bool) -> Self {
        match (is_property, is_async) {
            (true, _) => Self::Property,
            (_, true) => Self::Async,
            _ => Self::Plain,
        }
    }
}

impl FunctionState {
    fn new(name: &str, kind: FunctionKind) -> Self {
        Self {
            proto: Proto {
                name: name.to_string(),
                is_initializer: kind == FunctionKind::Initializer,
                ..Proto::default()
            },
            kind,
            scopes: Vec::new(),
            loops: Vec::new(),
            handlers: 0,
            last_captured: None,
            undeclared: Vec::new(),
        }
    }
}

enum Variable {
    Local { slot: u32, implicit: bool },
    Upvalue(u32),
    Global,
}

pub struct Compiler {
    functions: Vec<FunctionState>,
    inside_class: bool,
    errors: Vec<(Token, String)>,
}

impl Compiler {
    pub fn compile(statements: &[Stmt]) -> Result<Rc<Proto>, Vec<(Token, String)>> {
        let mut compiler = Self {
            functions: vec![FunctionState::new("script", FunctionKind::Script)],
            inside_class: false,
            errors: Vec::new(),
        };
        for stmt in statements {
            compiler.statement(stmt);
        }
        let script = compiler.finish_function();

        if compiler.errors.is_empty() {
            Ok(script)
        } else {
            Err(compiler.errors)
        }
    }

    fn current(&mut self) -> &mut FunctionState {
        self.functions
            .last_mut()
            .expect("a function being compiled")
    }

    fn emit(&mut self, op: Op) -> usize {
        let proto = &mut self.current().proto;
        let position = proto.positions.last().copied().unwrap_or(0);
        proto.code.push(op);
        proto.positions.push(position);
        proto.code.len() - 1
    }

    fn emit_at(&mut self, op: Op, token: &Token) -> usize {
        let position = self.token(token);
        let index = self.emit(op);
        self.current().proto.positions[index] = position;
        index
    }

    fn token(&mut self, token: &Token) -> u32 {
        let tokens = &mut self.current().proto.tokens;
        if let Some(last) = tokens.last() {
            if last.position == token.position && last.lexeme == token.lexeme {
                return tokens.len() as u32 - 1;
            }
        }
        tokens.push(token.clone());
        tokens.len() as u32 - 1
    }

    fn here(&mut self) -> u32 {
        self.current().proto.code.len() as u32
    }

    fn patch(&mut self, index: usize) {
        let here = self.here();
        match &mut self.current().proto.code[index] {
            Op::Jump(target)
            | Op::JumpIfFalse(target)
            | Op::JumpIfFalsePeek(target)
            | Op::JumpIfTruePeek(target)
            | Op::IterNext { exit: target, .. }
            | Op::PushHandler { target, .. } => *target = here,
            op => unreachable!("{op:?} is not a jump"),
        }
    }

    fn constant(&mut self, value: Value) {
        let constants = &mut self.current().proto.constants;
        constants.push(value);
        let index = constants.len() as u32 - 1;
        self.emit(Op::Const(index));
    }

    fn error(&mut self, token: &Token, message: &str) {
        self.errors.push((token.clone(), message.to_string()));
    }

    fn new_slot(&mut self) -> u32 {
        let proto = &mut self.current().proto;
        proto.slots += 1;
        proto.slots - 1
    }

    fn begin_scope(&mut self, statements: &[Stmt]) {
        let first_slot = self.current().proto.slots;
        self.current().scopes.push(Scope {
            locals: Vec::new(),
            reserved: HashMap::new(),
            first_slot,
        });
        self.reserve_declarations(statements);
    }

    fn reserve_declarations(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            match stmt {
                Stmt::Var { name, .. } | Stmt::Function { name, .. } | Stmt::Class { name, .. } => {
                    self.reserve(&name.lexeme)
                }
                Stmt::VarDestructure { names, .. } => {
                    for name in names {
                        self.reserve(&name.lexeme);
                    }
                }
                _ => {}
            }
        }
    }

    fn reserve(&mut self, name: &str) {
        let slot = self.new_slot();
        if let Some(scope) = self.current().scopes.last_mut() {
            scope.reserved.entry(name.to_string()).or_insert(slot);
        }
    }

    fn end_scope(&mut self) {
        let scope = self.current().scopes.pop().expect("an open scope");
        self.clear_locals(scope.first_slot);
    }

    fn clear_locals(&mut self, from: u32) {
        self.close_upvalues(from);
        let to = self.current().proto.slots;
        if from < to {
            self.emit(Op::ClearLocals { from, to });
        }
    }

    fn close_upvalues(&mut self, first_slot: u32) {
        if self.current().last_captured >= Some(first_slot) {
            self.emit(Op::CloseUpvalues(first_slot));
        }
    }

    fn declare(&mut self, name: &Token) -> Option<u32> {
        let scope = self.current().scopes.last()?;
        let exists = scope
            .locals
            .iter()
            .any(|local| local.name == name.lexeme && !local.implicit);
        let reserved = scope.reserved.get(&name.lexeme).copied();

        if exists {
            self.error(name, "Already a variable with this name in this scope.");
        }
        let slot = match reserved {
            Some(slot) => slot,
            None => self.new_slot(),
        };
        self.add_local(&name.lexeme, slot, false);
        Some(slot)
    }

    fn add_local(&mut self, name: &str, slot: u32, implicit: bool) {
        let scope = self.current().scopes.last_mut().expect("an open scope");
        scope.locals.push(Local {
            name: name.to_string(),
            slot,
            ready: implicit,
            implicit,
        });
    }

    fn mark_ready(&mut self) {
        if let Some(scope) = self.current().scopes.last_mut() {
            for local in &mut scope.locals {
                local.ready = true;
            }
        }
    }

    fn declare_ready(&mut self, name: &Token) -> Option<u32> {
        let slot = self.declare(name);
        self.mark_ready();
        slot
    }

    fn declare_hidden(&mut self, name: &str) -> u32 {
        let slot = self.new_slot();
        self.add_local(name, slot, false);
        self.mark_ready();
        slot
    }

    fn define(&mut self, slot: Option<u32>, name: &Token) {
        match slot {
            Some(slot) => self.emit(Op::DefineLocal(slot)),
            None => {
                let token = self.token(name);
                self.emit(Op::DefineGlobal { token })
            }
        };
    }

    fn resolve(&mut self, name: &str) -> Variable {
        let innermost = self.functions.len() - 1;

        for level in (0..=innermost).rev() {
            let found = self.functions[level]
                .scopes
                .iter()
                .rev()
                .flat_map(|scope| scope.locals.iter().rev())
                .find(|local| local.name == name)
                .map(|local| (local.slot, local.implicit));

            if let Some((slot, implicit)) = found {
                if level == innermost {
                    return Variable::Local { slot, implicit };
                }
                return Variable::Upvalue(self.capture(level, slot));
            }
        }

        for level in (0..innermost).rev() {
            let reserved = self.functions[level]
                .scopes
                .iter()
                .rev()
                .find_map(|scope| scope.reserved.get(name).copied());

            if let Some(slot) = reserved {
                self.functions[level].undeclared.push(slot);
                return Variable::Upvalue(self.capture(level, slot));
            }
        }

        Variable::Global
    }

    fn capture(&mut self, level: usize, slot: u32) -> u32 {
        let owner = &mut self.functions[level];
        owner.last_captured = owner.last_captured.max(Some(slot));

        let mut source = UpvalueSource {
            is_local: true,
            index: slot,
        };
        for function in &mut self.functions[level + 1..] {
            let upvalues = &mut function.proto.upvalues;
            let existing = upvalues
                .iter()
                .position(|u| u.is_local == source.is_local && u.index == source.index);
            let index = existing.unwrap_or_else(|| {
                upvalues.push(source);
                upvalues.len() - 1
            });
            source = UpvalueSource {
                is_local: false,
                index: index as u32,
            };
        }
        source.index
    }

    fn load(&mut self, name: &Token) {
        let op = match self.resolve(&name.lexeme) {
            Variable::Local { slot, .. } => Op::GetLocal(slot),
            Variable::Upvalue(index) => Op::GetUpvalue(index),
            Variable::Global => {
                let token = self.token(name);
                Op::GetGlobal { token }
            }
        };
        self.emit_at(op, name);
    }

    fn store(&mut self, name: &Token) {
        let op = match self.resolve(&name.lexeme) {
            Variable::Local {
                slot,
                implicit: false,
            } => Op::SetLocal(slot),
            Variable::Local { slot, .. } => Op::SetImplicit(slot),
            Variable::Upvalue(index) => Op::SetUpvalue(index),
            Variable::Global => {
                let token = self.token(name);
                Op::SetGlobal { token }
            }
        };
        self.emit_at(op, name);
    }

    fn finish_function(&mut self) -> Rc<Proto> {
        if self.current().proto.tokens.is_empty() {
            self.token(&Token::unknown());
        }
        self.emit(Op::Nil);
        self.emit(Op::Return);
        Rc::new(self.functions.pop().expect("a function").proto)
    }

    fn emit_closure(&mut self, proto: Rc<Proto>, token: &Token) {
        for slot in std::mem::take(&mut self.current().undeclared) {
            self.emit(Op::Undefine(slot));
        }
        let protos = &mut self.current().proto.protos;
        protos.push(proto);
        let index = protos.len() as u32 - 1;
        self.emit_at(Op::Closure(index), token);
    }

    fn default_value(&mut self, expr: &Expr) -> DefaultValue {
        if let Expr::Literal(literal) = expr {
            return DefaultValue::Constant(literal_value(literal));
        }
        self.functions
            .push(FunctionState::new("default", FunctionKind::Function));
        self.begin_scope(&[]);
        self.expression(expr);
        self.emit(Op::Return);
        DefaultValue::Computed(self.finish_function())
    }

    fn function(
        &mut self,
        name: &Token,
        params: &[Parameter],
        body: &[Stmt],
        kind: FunctionKind,
        doc: Option<String>,
        style: FunctionStyle,
    ) {
        let mut compiled_params = Vec::new();
        for param in params {
            compiled_params.push(Param {
                name: param.name.lexeme.clone(),
                default: param
                    .default_value
                    .as_ref()
                    .map(|expr| self.default_value(expr)),
            });
        }

        let mut state = FunctionState::new(&name.lexeme, kind);
        state.proto.params = compiled_params;
        state.proto.doc = doc;
        state.proto.is_property = style == FunctionStyle::Property;
        state.proto.is_async = style == FunctionStyle::Async;
        self.functions.push(state);

        self.begin_scope(&[]);
        for param in params {
            self.declare_ready(&param.name);
        }
        let is_method = matches!(kind, FunctionKind::Method | FunctionKind::Initializer);
        if is_method && !params.iter().any(|param| param.name.lexeme == SELF) {
            let slot = self.declare_hidden(SELF);
            self.current().proto.self_slot = Some(slot);
        }

        self.reserve_declarations(body);
        for stmt in body {
            self.statement(stmt);
        }

        let proto = self.finish_function();
        self.emit_closure(proto, name);
    }

    fn statement(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Expression(expr) => {
                self.expression(expr);
                self.emit(Op::Pop);
            }
            Stmt::Echo(expr) => {
                self.expression(expr);
                self.emit(Op::Echo);
            }
            Stmt::Var { name, initializer } => {
                let slot = self.declare(name);
                match initializer {
                    Some(expr) => self.expression(expr),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                self.mark_ready();
                self.define(slot, name);
            }
            Stmt::VarDestructure {
                names,
                is_dict,
                initializer,
            } => {
                self.expression(initializer);
                let slots: Vec<_> = names.iter().map(|name| self.declare_ready(name)).collect();

                let destructures = &mut self.current().proto.destructures;
                destructures.push(names.iter().map(|name| name.lexeme.clone()).collect());
                let index = destructures.len() as u32 - 1;
                let token = names.first().cloned().unwrap_or_else(Token::unknown);
                self.emit_at(
                    if *is_dict {
                        Op::DestructureDict(index)
                    } else {
                        Op::DestructureList(index)
                    },
                    &token,
                );
                for (name, slot) in names.iter().zip(slots).rev() {
                    self.define(slot, name);
                }
            }
            Stmt::Block(statements) => {
                self.begin_scope(statements);
                for stmt in statements {
                    self.statement(stmt);
                }
                self.end_scope();
            }
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.expression(condition);
                let to_else = self.emit(Op::JumpIfFalse(0));
                self.statement(then_branch);
                if let Some(else_branch) = else_branch {
                    let to_end = self.emit(Op::Jump(0));
                    self.patch(to_else);
                    self.statement(else_branch);
                    self.patch(to_end);
                } else {
                    self.patch(to_else);
                }
            }
            Stmt::While { condition, body } => {
                let start = self.here();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0));
                self.loop_body(body, |compiler| {
                    compiler.emit(Op::Jump(start));
                });
                self.patch(exit);
            }
            Stmt::For {
                initializer,
                condition,
                increment,
                body,
            } => {
                self.begin_scope(&[]);
                if let Some(initializer) = initializer {
                    self.statement(initializer);
                }
                let start = self.here();
                self.expression(condition);
                let exit = self.emit(Op::JumpIfFalse(0));
                self.loop_body(body, |compiler| {
                    if let Some(increment) = increment {
                        compiler.expression(increment);
                        compiler.emit(Op::Pop);
                    }
                    compiler.emit(Op::Jump(start));
                });
                self.patch(exit);
                self.end_scope();
            }
            Stmt::ForIn {
                var_name,
                collection,
                body,
            } => {
                self.expression(collection);
                self.begin_scope(&[]);
                let state = self.new_slot();
                self.new_slot();
                self.emit_at(
                    Op::IterStart {
                        slot: state,
                        comprehension: false,
                    },
                    var_name,
                );
                let start = self.here();
                let exit = self.emit(Op::IterNext {
                    slot: state,
                    exit: 0,
                });
                let slot = self.declare_ready(var_name);
                self.define(slot, var_name);
                self.loop_body(body, |compiler| {
                    compiler.close_upvalues(state);
                    compiler.emit(Op::Jump(start));
                });
                self.patch(exit);
                self.end_scope();
            }
            Stmt::Break { keyword } | Stmt::Continue { keyword } => {
                let is_break = matches!(stmt, Stmt::Break { .. });
                let handlers = self.current().handlers;
                let Some(outer_handlers) = self.current().loops.last().map(|l| l.handlers) else {
                    let word = if is_break { "break" } else { "continue" };
                    self.error(keyword, &format!("Can't use '{word}' outside of a loop."));
                    return;
                };
                for _ in outer_handlers..handlers {
                    self.emit(Op::PopHandler);
                }
                let jump = self.emit(Op::Jump(0));
                if let Some(current_loop) = self.current().loops.last_mut() {
                    if is_break {
                        current_loop.breaks.push(jump);
                    } else {
                        current_loop.continues.push(jump);
                    }
                }
            }
            Stmt::Function {
                name,
                params,
                body,
                doc,
                is_property,
                is_async,
                decorators,
            } => {
                let slot = self.declare_ready(name);
                if let (Some(slot), false) = (slot, decorators.is_empty()) {
                    self.emit(Op::Undefine(slot));
                }
                let kind = FunctionKind::Function;
                let style = FunctionStyle::new(*is_property, *is_async);
                self.function(name, params, body, kind, doc.clone(), style);
                self.decorators(decorators, false);
                self.define(slot, name);
            }
            Stmt::Return { keyword, value } => {
                match self.current().kind {
                    FunctionKind::Script => {
                        self.error(keyword, "Can't return from top-level code.")
                    }
                    FunctionKind::Initializer if value.is_some() => {
                        self.error(keyword, "Can't return a value from an initializer.")
                    }
                    _ => {}
                }
                match value {
                    Some(expr) => self.expression(expr),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                self.emit(Op::Return);
            }
            Stmt::Class {
                name,
                super_classes,
                methods,
                class_variables,
                doc,
            } => self.class(name, super_classes, methods, class_variables, doc),
            Stmt::TryCatch {
                try_branch,
                exception_var,
                catch_branch,
            } => {
                let slot = self.current().proto.slots;
                let handler = self.emit(Op::PushHandler { target: 0, slot });
                self.current().handlers += 1;
                self.statement(try_branch);
                self.current().handlers -= 1;
                self.emit(Op::PopHandler);
                let to_end = self.emit(Op::Jump(0));

                self.patch(handler);
                self.begin_scope(&[]);
                let slot = self.declare_ready(exception_var);
                self.define(slot, exception_var);
                self.statement(catch_branch);
                self.end_scope();
                self.patch(to_end);
            }
            Stmt::Throw { keyword, value } => {
                self.expression(value);
                self.emit_at(Op::Throw, keyword);
            }
        }
    }

    fn loop_body(&mut self, body: &Stmt, next: impl FnOnce(&mut Self)) {
        let first_slot = self.current().proto.slots;
        let handlers = self.current().handlers;
        self.current().loops.push(Loop {
            breaks: Vec::new(),
            continues: Vec::new(),
            handlers,
        });
        self.statement(body);
        let finished = self.current().loops.pop().expect("an open loop");

        if finished.continues.is_empty() {
            self.close_upvalues(first_slot);
        } else {
            for jump in finished.continues {
                self.patch(jump);
            }
            self.clear_locals(first_slot);
        }
        next(self);

        if !finished.breaks.is_empty() {
            for jump in finished.breaks {
                self.patch(jump);
            }
            self.clear_locals(first_slot);
        }
    }

    fn decorators(&mut self, decorators: &[Expr], method: bool) {
        for decorator in decorators {
            self.expression(decorator);
            self.emit(Op::Decorate { method });
        }
    }

    fn class(
        &mut self,
        name: &Token,
        super_classes: &[Expr],
        methods: &[Stmt],
        class_variables: &[Stmt],
        doc: &Option<String>,
    ) {
        let slot = self.declare_ready(name);

        let mut spec = ClassSpec {
            name: name.lexeme.clone(),
            doc: doc.clone(),
            superclasses: Vec::new(),
            variables: Vec::new(),
            methods: Vec::new(),
        };
        for super_expr in super_classes {
            let token = match super_expr {
                Expr::Variable { name } | Expr::Get { name, .. } => name,
                _ => name,
            };
            if matches!(super_expr, Expr::Variable { .. }) && token.lexeme == name.lexeme {
                self.error(token, "A class can't inherit from itself.");
            }
            self.expression(super_expr);
            spec.superclasses.push(token.clone());
        }

        let outer_inside_class = std::mem::replace(&mut self.inside_class, true);
        self.begin_scope(&[]);
        let super_slot = self.declare_hidden(SUPER);
        let index = self.current().proto.classes.len() as u32;
        self.current().proto.classes.push(ClassSpec {
            name: spec.name.clone(),
            doc: None,
            superclasses: std::mem::take(&mut spec.superclasses),
            variables: Vec::new(),
            methods: Vec::new(),
        });
        self.emit_at(
            Op::Superclasses {
                class: index,
                slot: super_slot,
            },
            name,
        );
        self.emit(Op::Nil);
        self.define(slot, name);

        for stmt in class_variables {
            if let Stmt::Var { name, initializer } = stmt {
                match initializer {
                    Some(expr) => self.expression(expr),
                    None => {
                        self.emit(Op::Nil);
                    }
                }
                spec.variables.push(name.lexeme.clone());
            }
        }

        for stmt in methods {
            if let Stmt::Function {
                name,
                params,
                body,
                doc,
                is_property,
                is_async,
                decorators,
            } = stmt
            {
                let kind = if name.lexeme == "__init__" {
                    FunctionKind::Initializer
                } else {
                    FunctionKind::Method
                };
                if kind == FunctionKind::Initializer && *is_async {
                    self.error(name, "An initializer can't be async.");
                }
                let style = FunctionStyle::new(*is_property, *is_async);
                self.function(name, params, body, kind, doc.clone(), style);
                if !decorators.is_empty() {
                    self.emit(Op::Dup);
                    self.decorators(decorators, true);
                    self.emit(Op::BindDecorated);
                }
                spec.methods.push(name.lexeme.clone());
            }
        }

        let reserved = &mut self.current().proto.classes[index as usize];
        reserved.doc = spec.doc;
        reserved.variables = spec.variables;
        reserved.methods = spec.methods;
        self.emit_at(Op::Class(index), name);
        self.end_scope();
        self.inside_class = outer_inside_class;

        self.define(slot, name);
    }

    fn expression(&mut self, expr: &Expr) {
        match expr {
            Expr::Literal(literal) => match literal {
                Literal::Nil => {
                    self.emit(Op::Nil);
                }
                Literal::Bool(true) => {
                    self.emit(Op::True);
                }
                Literal::Bool(false) => {
                    self.emit(Op::False);
                }
                _ => self.constant(literal_value(literal)),
            },
            Expr::Grouping(expr) => self.expression(expr),
            Expr::Variable { name } => {
                let is_uninitialized = self.current().scopes.last().is_some_and(|scope| {
                    scope
                        .locals
                        .iter()
                        .any(|local| local.name == name.lexeme && !local.ready)
                });
                if is_uninitialized {
                    self.error(name, "Can't read local variable in its own initializer.");
                }
                self.load(name);
            }
            Expr::This { keyword } => {
                if !self.inside_class {
                    self.error(keyword, "Can't use 'self' outside of a class.");
                    return;
                }
                self.load(keyword);
            }
            Expr::Super { keyword, method } => {
                if !self.inside_class {
                    self.error(keyword, "Can't use 'super' outside of a class.");
                    return;
                }
                self.load(&keyword.replaced(TokenType::This, SELF));
                self.load(&keyword.replaced(TokenType::Super, SUPER));
                let token = self.token(method);
                self.emit_at(Op::GetSuper { token }, method);
            }
            Expr::Unary { operator, right } => {
                self.expression(right);
                let op = match operator.r#type {
                    TokenType::Minus => Op::Negate,
                    TokenType::Bang => Op::Not,
                    TokenType::Tilde => Op::Invert,
                    _ => unreachable!(),
                };
                self.emit_at(op, operator);
            }
            Expr::Binary {
                left,
                operator,
                right,
            } => {
                self.expression(left);
                self.expression(right);
                self.emit_at(Op::Binary(binary_op(&operator.r#type)), operator);
            }
            Expr::Logical {
                left,
                operator,
                right,
            } => {
                self.expression(left);
                let jump = self.emit(match operator.r#type {
                    TokenType::Or => Op::JumpIfTruePeek(0),
                    _ => Op::JumpIfFalsePeek(0),
                });
                self.emit(Op::Pop);
                self.expression(right);
                self.patch(jump);
            }
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
            } => {
                self.expression(condition);
                let to_else = self.emit(Op::JumpIfFalse(0));
                self.expression(then_branch);
                let to_end = self.emit(Op::Jump(0));
                self.patch(to_else);
                self.expression(else_branch);
                self.patch(to_end);
            }
            Expr::Assign { name, value } => {
                self.expression(value);
                self.store(name);
            }
            Expr::MultiAssign { targets, values } => self.multi_assign(targets, values),
            Expr::Call {
                callee,
                paren,
                arguments,
            } => self.call(callee, paren, arguments),
            Expr::Get { object, name } => {
                self.expression(object);
                let token = self.token(name);
                self.emit_at(Op::GetAttr { token }, name);
            }
            Expr::Set {
                object,
                name,
                value,
            } => {
                self.expression(object);
                self.expression(value);
                let token = self.token(name);
                self.emit_at(Op::SetAttr { token }, name);
            }
            Expr::List { elements } => {
                for element in elements {
                    self.expression(element);
                }
                self.emit(Op::List(elements.len() as u32));
            }
            Expr::Dict { entries } => {
                for (key, value) in entries {
                    self.expression(key);
                    self.expression(value);
                }
                self.emit(Op::Dict(entries.len() as u32));
            }
            Expr::ListComprehension {
                element,
                var_name,
                collection,
                guard,
            } => {
                self.expression(collection);
                self.begin_scope(&[]);
                let state = self.new_slot();
                self.new_slot();
                let result = self.new_slot();
                self.emit_at(
                    Op::IterStart {
                        slot: state,
                        comprehension: true,
                    },
                    var_name,
                );
                self.emit(Op::List(0));
                self.emit(Op::DefineLocal(result));

                let start = self.here();
                let exit = self.emit(Op::IterNext {
                    slot: state,
                    exit: 0,
                });
                let slot = self.declare_ready(var_name);
                self.define(slot, var_name);
                let skip = guard.as_ref().map(|guard| {
                    self.expression(guard);
                    self.emit(Op::JumpIfFalse(0))
                });
                self.expression(element);
                self.emit(Op::Append(result));
                if let Some(skip) = skip {
                    self.patch(skip);
                }
                self.emit(Op::Jump(start));
                self.patch(exit);
                self.emit(Op::GetLocal(result));
                self.end_scope();
            }
            Expr::Subscript {
                object,
                index,
                paren,
            } => {
                self.expression(object);
                self.index(index, paren);
                self.emit_at(Op::GetIndex, paren);
            }
            Expr::SubscriptAssign {
                object,
                index,
                value,
                paren,
            } => {
                self.expression(object);
                self.index(index, paren);
                self.expression(value);
                self.emit_at(Op::SetIndex, paren);
            }
            Expr::Slice { start, end, step } => {
                for part in [start, end, step].into_iter().flatten() {
                    self.expression(part);
                }
                self.emit(Op::Slice {
                    start: start.is_some(),
                    end: end.is_some(),
                    step: step.is_some(),
                });
            }
            Expr::Interpolate { parts } => {
                for part in parts {
                    self.expression(part);
                }
                self.emit(Op::Interpolate(parts.len() as u32));
            }
            Expr::Await { keyword, value } => {
                self.expression(value);
                let function = self.current();
                if !function.proto.is_async && function.kind != FunctionKind::Script {
                    self.error(keyword, "Can't use 'await' outside of an async function.");
                }
                self.emit_at(Op::Await, keyword);
            }
            Expr::Lambda {
                params,
                body,
                is_async,
            } => {
                let position = params.first().map(|param| param.name.clone());
                let name = position
                    .unwrap_or_else(Token::unknown)
                    .replaced(TokenType::Identifier, "anonymous");
                let style = FunctionStyle::new(false, *is_async);
                self.function(&name, params, body, FunctionKind::Function, None, style);
            }
        }
    }

    fn index(&mut self, index: &Expr, paren: &Token) {
        self.expression(index);
        if let Expr::Slice { .. } = index {
            let position = self.token(paren);
            if let Some(last) = self.current().proto.positions.last_mut() {
                *last = position;
            }
        }
    }

    fn multi_assign(&mut self, targets: &[Expr], values: &[Expr]) {
        for value in values {
            self.expression(value);
        }
        let position = match &targets[0] {
            Expr::Variable { name } | Expr::Get { name, .. } => name.clone(),
            Expr::Subscript { paren, .. } => paren.clone(),
            _ => unreachable!("the parser only allows assignable targets"),
        };
        self.emit_at(
            Op::Unpack {
                values: values.len() as u32,
                targets: targets.len() as u32,
            },
            &position,
        );

        for (i, target) in targets.iter().enumerate() {
            self.emit(Op::UnpackItem(i as u32));
            match target {
                Expr::Variable { name } => self.multi_assign_variable(name),
                Expr::Get { object, name } => {
                    self.expression(object);
                    let token = self.token(name);
                    self.emit_at(Op::StoreAttr { token }, name);
                }
                Expr::Subscript {
                    object,
                    index,
                    paren,
                } => {
                    self.expression(object);
                    self.index(index, paren);
                    self.emit_at(Op::StoreIndex, paren);
                }
                _ => unreachable!("the parser only allows assignable targets"),
            }
        }
    }

    fn multi_assign_variable(&mut self, name: &Token) {
        match self.resolve(&name.lexeme) {
            Variable::Global if self.current().scopes.is_empty() => {
                let token = self.token(name);
                self.emit_at(Op::AssignGlobal { token }, name);
            }
            Variable::Global => {
                let slot = self.new_slot();
                self.add_local(&name.lexeme, slot, true);
                self.emit(Op::Undefine(slot));
                self.emit_at(Op::AssignImplicit(slot), name);
            }
            Variable::Local {
                slot,
                implicit: true,
            } => {
                self.emit_at(Op::AssignImplicit(slot), name);
            }
            _ => {
                self.store(name);
                self.emit(Op::Pop);
            }
        }
    }

    fn call(&mut self, callee: &Expr, paren: &Token, arguments: &[Argument]) {
        let method = match callee {
            Expr::Get { object, name } => {
                self.expression(object);
                Some(name)
            }
            _ => {
                self.expression(callee);
                None
            }
        };

        let mut names = Vec::new();
        for argument in arguments {
            match argument {
                Argument::Positional(value) => {
                    self.expression(value);
                    names.push(None);
                }
                Argument::Keyword { name, value } => {
                    self.expression(value);
                    names.push(Some(name.clone()));
                }
            }
        }
        let keywords = names
            .iter()
            .any(Option::is_some)
            .then(|| Rc::from(names.as_slice()));
        let args = arguments.len() as u32;

        match (method, keywords) {
            (Some(name), keywords) => {
                let calls = &mut self.current().proto.method_calls;
                calls.push(MethodCall {
                    args,
                    paren: paren.clone(),
                    keywords,
                });
                let index = calls.len() as u32 - 1;
                self.emit_at(Op::CallMethod(index), name);
            }
            (None, Some(keywords)) => {
                let calls = &mut self.current().proto.keyword_calls;
                calls.push(keywords);
                let index = calls.len() as u32 - 1;
                self.emit_at(Op::CallKeyword(index), paren);
            }
            (None, None) => {
                self.emit_at(Op::Call(args), paren);
            }
        }
    }
}

fn literal_value(literal: &Literal) -> Value {
    match literal {
        Literal::Number(n) => Value::Number(*n),
        Literal::String(s) => Value::String(s.clone()),
        Literal::Bool(b) => Value::Bool(*b),
        Literal::Nil => Value::Nil,
    }
}

pub fn binary_op(operator: &TokenType) -> BinaryOp {
    match operator {
        TokenType::Plus => BinaryOp::Add,
        TokenType::Minus => BinaryOp::Sub,
        TokenType::Star => BinaryOp::Mul,
        TokenType::Slash => BinaryOp::Div,
        TokenType::Percent => BinaryOp::Mod,
        TokenType::Ampersand => BinaryOp::BitAnd,
        TokenType::Pipe => BinaryOp::BitOr,
        TokenType::Caret => BinaryOp::BitXor,
        TokenType::LessLess => BinaryOp::Shl,
        TokenType::GreaterGreater => BinaryOp::Shr,
        TokenType::Greater => BinaryOp::Greater,
        TokenType::GreaterEqual => BinaryOp::GreaterEqual,
        TokenType::Less => BinaryOp::Less,
        TokenType::LessEqual => BinaryOp::LessEqual,
        TokenType::EqualEqual => BinaryOp::Equal,
        TokenType::BangEqual => BinaryOp::NotEqual,
        _ => unreachable!("not a binary operator"),
    }
}
