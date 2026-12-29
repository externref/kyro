use super::types::{Function, Param, Returns};
use crate::{
    interpreter::compiler::Compiler,
    parser::{
        expr::{Argument, Expr},
        parser::Parser,
        scanner::Scanner,
        stmt::{Parameter, Stmt},
        tokens::{Position, Token, TokenType},
    },
};
use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

const END: Position = Position {
    line: u32::MAX,
    column: u32::MAX,
};

pub type Range = (Position, Position);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Variable,
    Parameter,
    Function,
    Class,
    Method,
    Property,
    Field,
}

#[derive(Clone, Debug)]
pub enum Source {
    Value(Expr),
    Item(Expr, usize),
    ElementOf(Expr),
    SelfOf(usize),
    Caught,
}

#[derive(Debug)]
pub struct Symbol {
    pub name: String,
    pub kind: Kind,
    pub token: Token,
    pub range: Range,
    pub extent: Range,
    pub owner: Option<usize>,
    pub is_global: bool,
    pub sources: Vec<Source>,
    pub function: Option<Rc<Function>>,
    pub superclasses: Vec<Expr>,
    pub members: Vec<usize>,
    pub doc: Option<String>,
}

#[derive(Clone, Debug)]
pub enum Target {
    Symbol(usize),
    Unresolved,
    Member(Expr),
    Super(usize),
    Keyword(Expr),
}

#[derive(Clone, Debug)]
pub struct Reference {
    pub token: Token,
    pub target: Target,
}

pub struct Analysis {
    pub file: Rc<str>,
    pub chars: Vec<char>,
    line_starts: Vec<usize>,
    pub tokens: Vec<Token>,
    indexes: HashMap<Position, usize>,
    pairs: HashMap<usize, usize>,
    enclosing: Vec<Option<usize>>,
    pub errors: Vec<(Token, String)>,
    pub is_broken: bool,
    pub symbols: Vec<Symbol>,
    pub references: BTreeMap<Position, Reference>,
    pub globals: HashMap<String, usize>,
    // values assigned to names without a declaration, which fails when it runs
    pub undeclared: BTreeMap<Position, (String, Expr)>,
    pub doc: Option<String>,
}

pub fn end_of(token: &Token) -> Position {
    let mut end = token.position;
    for c in token.lexeme.chars() {
        if c == '\n' {
            end.line += 1;
            end.column = 0;
        } else {
            end.column += 1;
        }
    }
    end
}

pub fn returned_values(statements: &[Stmt]) -> Vec<Expr> {
    fn collect(stmt: &Stmt, values: &mut Vec<Expr>) {
        match stmt {
            Stmt::Return { value, .. } => values.extend(value.clone()),
            Stmt::Block(body) => body.iter().for_each(|stmt| collect(stmt, values)),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect(then_branch, values);
                if let Some(branch) = else_branch {
                    collect(branch, values);
                }
            }
            Stmt::While { body, .. } | Stmt::For { body, .. } | Stmt::ForIn { body, .. } => {
                collect(body, values);
            }
            Stmt::TryCatch {
                try_branch,
                catch_branch,
                ..
            } => {
                collect(try_branch, values);
                collect(catch_branch, values);
            }
            _ => {}
        }
    }
    let mut values = Vec::new();
    statements
        .iter()
        .for_each(|stmt| collect(stmt, &mut values));
    values
}

impl Analysis {
    pub fn new(file: Rc<str>, text: &str) -> Self {
        let (tokens, mut errors) = Scanner::new(&file, text).scan_tokens();
        let mut parser = Parser::new(tokens.clone());
        let statements = parser.parse();
        errors.append(&mut parser.errors);
        let is_broken = !errors.is_empty();
        if !is_broken && let Err(found) = Compiler::compile(&statements) {
            errors = found;
        }

        let chars: Vec<char> = text.chars().collect();
        let newlines = chars.iter().enumerate().filter(|(_, c)| **c == '\n');
        let line_starts = [0]
            .into_iter()
            .chain(newlines.map(|(i, _)| i + 1))
            .collect();
        let (pairs, enclosing) = match_brackets(&tokens);
        let analysis = Self {
            file,
            chars,
            line_starts,
            indexes: (tokens.iter().enumerate())
                .map(|(index, token)| (token.position, index))
                .collect(),
            pairs,
            enclosing,
            tokens,
            errors,
            is_broken,
            symbols: Vec::new(),
            references: BTreeMap::new(),
            globals: HashMap::new(),
            undeclared: BTreeMap::new(),
            doc: parser.module_doc,
        };

        let mut resolver = Resolver {
            analysis,
            frames: vec![Vec::new()],
            classes: Vec::new(),
        };
        resolver.reserve(&statements);
        resolver.statements(&statements);
        resolver.refer_to_late_globals();
        resolver.analysis
    }

    pub fn line(&self, line: u32) -> &[char] {
        let index = line.saturating_sub(1) as usize;
        let Some(&start) = self.line_starts.get(index) else {
            return &[];
        };
        let end = self.line_starts.get(index + 1).map(|end| end - 1);
        let line = &self.chars[start..end.unwrap_or(self.chars.len())];
        line.strip_suffix(&['\r']).unwrap_or(line)
    }

    pub fn offset(&self, position: Position) -> usize {
        let index = position.line.saturating_sub(1) as usize;
        let Some(&start) = self.line_starts.get(index) else {
            return self.chars.len();
        };
        start + (position.column as usize).min(self.line(position.line).len())
    }

    pub fn position(&self, offset: usize) -> Position {
        let line = self.line_starts.partition_point(|&start| start <= offset);
        Position {
            line: line as u32,
            column: (offset - self.line_starts[line - 1]) as u32,
        }
    }

    pub fn end(&self) -> Position {
        let line = self.line_starts.len() as u32;
        let start = self.line_starts.last().copied().unwrap_or(0);
        Position {
            line,
            column: (self.chars.len() - start) as u32,
        }
    }

    pub fn reference_at(&self, position: Position) -> Option<&Reference> {
        let (_, reference) = self.references.range(..=position).next_back()?;
        (position <= end_of(&reference.token)).then_some(reference)
    }

    pub fn token_at(&self, position: Position) -> Option<usize> {
        let after = self
            .tokens
            .partition_point(|token| token.position <= position);
        let index = after.checked_sub(1)?;
        (position <= end_of(&self.tokens[index])).then_some(index)
    }

    pub fn visible(&self, position: Position) -> Vec<usize> {
        let mut found: Vec<usize> = (0..self.symbols.len())
            .filter(|&index| {
                let symbol = &self.symbols[index];
                let (start, end) = symbol.extent;
                let is_lexical = matches!(
                    symbol.kind,
                    Kind::Variable | Kind::Parameter | Kind::Function | Kind::Class
                );
                let is_declared = symbol.is_global || symbol.token.position < position;
                is_lexical && start <= position && position <= end && is_declared
            })
            .collect();
        found.sort_by_key(|&index| {
            let symbol = &self.symbols[index];
            std::cmp::Reverse((symbol.extent.0, symbol.token.position))
        });
        let mut names = std::collections::HashSet::new();
        found.retain(|&index| names.insert(self.symbols[index].name.clone()));
        found
    }

    pub fn class_at(&self, position: Position) -> Option<usize> {
        (0..self.symbols.len())
            .filter(|&index| {
                let symbol = &self.symbols[index];
                let (start, end) = symbol.range;
                symbol.kind == Kind::Class && start <= position && position <= end
            })
            .max_by_key(|&index| self.symbols[index].range.0)
    }

    pub fn make_function(
        &self,
        name: &str,
        params: &[Parameter],
        body: &[Stmt],
        is_async: bool,
    ) -> Function {
        let params = params
            .iter()
            .map(|param| Param {
                name: param.name.lexeme.clone(),
                default: (param.default_value.as_ref())
                    .map(|_| self.default_text(&param.name).unwrap_or("...".to_string())),
            })
            .collect();
        Function {
            name: name.to_string(),
            params,
            returns: Returns::Values(returned_values(body)),
            is_async,
            file: self.file.clone(),
            ..Function::default()
        }
    }

    fn default_text(&self, name: &Token) -> Option<String> {
        let first = self.indexes.get(&name.position)? + 2;
        let last = self.skip_until(first, &[TokenType::Comma, TokenType::RightParen])?;
        let start = self.offset(self.tokens.get(first)?.position);
        let end = self.offset(end_of(&self.tokens[last.checked_sub(1)?]));
        let text: String = self.chars.get(start..end)?.iter().collect();
        Some(text.split_whitespace().collect::<Vec<_>>().join(" "))
    }

    // finds the next token of these types that isn't inside of brackets
    fn skip_until(&self, from: usize, types: &[TokenType]) -> Option<usize> {
        let mut index = from;
        while let Some(token) = self.tokens.get(index) {
            if types.contains(&token.r#type) {
                return Some(index);
            }
            index = match self.pairs.get(&index) {
                Some(&close) if close > index => close + 1,
                _ => index + 1,
            };
        }
        None
    }

    fn body_end(&self, close: usize) -> Position {
        let next = close + 1;
        let is_block = |index: usize| self.tokens[index].r#type == TokenType::LeftBrace;
        if next < self.tokens.len() && is_block(next) {
            return self.closing(next);
        }
        let end = self.skip_until(next, &[TokenType::Semicolon]);
        end.map_or(END, |index| end_of(&self.tokens[index]))
    }

    fn closing(&self, open: usize) -> Position {
        self.pairs
            .get(&open)
            .map_or(END, |&close| end_of(&self.tokens[close]))
    }

    fn extent(&self, name: &Token) -> Range {
        let everything = (Position::default(), END);
        let Some(&index) = self.indexes.get(&name.position) else {
            let end = Position {
                column: u32::MAX,
                ..name.position
            };
            return (name.position, end);
        };
        let mut enclosing = self.enclosing[index];
        while let Some(open) = enclosing {
            let is_pattern = open > 0 && self.tokens[open - 1].r#type == TokenType::Var;
            match self.tokens[open].r#type {
                _ if is_pattern => {}
                TokenType::LeftParen => {
                    let close = self.pairs.get(&open);
                    let end = close.map_or(END, |&close| self.body_end(close));
                    return (name.position, end);
                }
                _ => return (self.tokens[open].position, self.closing(open)),
            }
            enclosing = self.enclosing[open];
        }
        everything
    }

    fn range(&self, name: &Token, kind: Kind) -> Range {
        let own = (name.position, end_of(name));
        let Some(&index) = self.indexes.get(&name.position) else {
            return own;
        };
        let mut start = index;
        while start > 0
            && matches!(
                self.tokens[start - 1].r#type,
                TokenType::Fn
                    | TokenType::Async
                    | TokenType::Property
                    | TokenType::Class
                    | TokenType::Var
            )
        {
            start -= 1;
        }
        let end = match kind {
            Kind::Function | Kind::Class | Kind::Method | Kind::Property => self
                .skip_until(index, &[TokenType::LeftBrace])
                .map(|open| self.closing(open)),
            Kind::Variable if start < index => {
                let stops = [TokenType::Semicolon, TokenType::In, TokenType::RightParen];
                self.skip_until(index, &stops)
                    .map(|end| end_of(&self.tokens[end]))
            }
            Kind::Field if start < index => self
                .skip_until(index, &[TokenType::Semicolon])
                .map(|end| end_of(&self.tokens[end])),
            _ => return own,
        };
        let end = end.unwrap_or(own.1).min(self.end()).max(own.1);
        (self.tokens[start].position, end)
    }

    fn comment_above(&self, line: u32) -> Option<String> {
        let mut lines = Vec::new();
        for above in (1..line).rev() {
            let text: String = self.line(above).iter().collect();
            let Some(comment) = text.trim().strip_prefix("//") else {
                break;
            };
            lines.push(comment.strip_prefix(' ').unwrap_or(comment).to_string());
        }
        lines.reverse();
        (!lines.is_empty()).then(|| lines.join("\n"))
    }
}

fn match_brackets(tokens: &[Token]) -> (HashMap<usize, usize>, Vec<Option<usize>>) {
    let mut pairs = HashMap::new();
    let mut enclosing = Vec::with_capacity(tokens.len());
    let mut open: Vec<usize> = Vec::new();
    for (index, token) in tokens.iter().enumerate() {
        let opener = match token.r#type {
            TokenType::RightParen => Some(TokenType::LeftParen),
            TokenType::RightBracket => Some(TokenType::LeftBracket),
            TokenType::RightBrace => Some(TokenType::LeftBrace),
            _ => None,
        };
        if let Some(opener) = opener
            && let Some(level) = (open.iter()).rposition(|&index| tokens[index].r#type == opener)
        {
            pairs.insert(open[level], index);
            pairs.insert(index, open[level]);
            open.truncate(level);
        }
        enclosing.push(open.last().copied());
        if matches!(
            token.r#type,
            TokenType::LeftParen | TokenType::LeftBracket | TokenType::LeftBrace
        ) {
            open.push(index);
        }
    }
    (pairs, enclosing)
}

#[derive(Default)]
struct Scope {
    ready: HashMap<String, usize>,
    later: HashMap<String, usize>,
}

// finds what each name refers to, with the same rules as the compiler
struct Resolver {
    analysis: Analysis,
    frames: Vec<Vec<Scope>>,
    classes: Vec<usize>,
}

impl Resolver {
    fn scope(&mut self) -> Option<&mut Scope> {
        self.frames.last_mut().and_then(|frame| frame.last_mut())
    }

    fn in_scope(&mut self, statements: &[Stmt], work: impl FnOnce(&mut Self)) {
        if let Some(frame) = self.frames.last_mut() {
            frame.push(Scope::default());
        }
        self.reserve(statements);
        work(self);
        if let Some(frame) = self.frames.last_mut() {
            frame.pop();
        }
    }

    fn reserve(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            let (names, kind) = match stmt {
                Stmt::Var { name, .. } => (std::slice::from_ref(name), Kind::Variable),
                Stmt::VarDestructure { names, .. } => (names.as_slice(), Kind::Variable),
                Stmt::Function { name, .. } => (std::slice::from_ref(name), Kind::Function),
                Stmt::Class { name, .. } => (std::slice::from_ref(name), Kind::Class),
                _ => continue,
            };
            for name in names {
                let is_new = match self.scope() {
                    Some(scope) => !scope.later.contains_key(&name.lexeme),
                    None => !self.analysis.globals.contains_key(&name.lexeme),
                };
                if !is_new {
                    continue;
                }
                let symbol = self.create(name, kind);
                match self.scope() {
                    Some(scope) => scope.later.insert(name.lexeme.clone(), symbol),
                    None => self.analysis.globals.insert(name.lexeme.clone(), symbol),
                };
            }
        }
    }

    fn create(&mut self, name: &Token, kind: Kind) -> usize {
        let analysis = &mut self.analysis;
        let is_global = self.frames.len() == 1
            && self.frames[0].is_empty()
            && matches!(kind, Kind::Variable | Kind::Function | Kind::Class);
        let range = analysis.range(name, kind);
        analysis.symbols.push(Symbol {
            name: name.lexeme.clone(),
            kind,
            token: name.clone(),
            range,
            extent: analysis.extent(name),
            owner: None,
            is_global,
            sources: Vec::new(),
            function: None,
            superclasses: Vec::new(),
            members: Vec::new(),
            doc: match kind {
                Kind::Parameter => None,
                _ => analysis.comment_above(range.0.line),
            },
        });
        analysis.symbols.len() - 1
    }

    fn declare(&mut self, name: &Token, kind: Kind) -> usize {
        let reserved = match self.scope() {
            Some(scope) => scope.later.get(&name.lexeme).copied(),
            None => self.analysis.globals.get(&name.lexeme).copied(),
        };
        let symbol = reserved.unwrap_or_else(|| self.create(name, kind));
        match self.scope() {
            Some(scope) => scope.ready.insert(name.lexeme.clone(), symbol),
            None => self.analysis.globals.insert(name.lexeme.clone(), symbol),
        };
        self.refer(name, Target::Symbol(symbol));
        symbol
    }

    fn refer(&mut self, token: &Token, target: Target) {
        let reference = Reference {
            token: token.clone(),
            target,
        };
        let references = &mut self.analysis.references;
        references.insert(token.position, reference);
    }

    fn resolve(&self, name: &str) -> Option<usize> {
        let innermost = self.frames.len() - 1;
        let find = |level: usize, get: fn(&Scope) -> &HashMap<String, usize>| {
            let scopes = self.frames[level].iter().rev();
            scopes.filter_map(|scope| get(scope).get(name)).next()
        };
        (0..=innermost)
            .rev()
            .find_map(|level| find(level, |scope| &scope.ready))
            .or_else(|| {
                (0..innermost)
                    .rev()
                    .find_map(|level| find(level, |scope| &scope.later))
            })
            .or_else(|| self.analysis.globals.get(name))
            .copied()
    }

    fn name(&mut self, token: &Token) -> Option<usize> {
        let symbol = self.resolve(&token.lexeme);
        self.refer(token, symbol.map_or(Target::Unresolved, Target::Symbol));
        symbol
    }

    fn class_of_self(&self) -> Option<usize> {
        let Some(symbol) = self.resolve("self") else {
            return self.classes.last().copied();
        };
        match self.analysis.symbols[symbol].sources.first() {
            Some(Source::SelfOf(class)) => Some(*class),
            _ => None,
        }
    }

    // globals that `a, b = 1, 2;` creates are only known after the code before it
    fn refer_to_late_globals(&mut self) {
        let globals = &self.analysis.globals;
        for reference in self.analysis.references.values_mut() {
            if let Target::Unresolved = reference.target
                && let Some(&symbol) = globals.get(&reference.token.lexeme)
            {
                reference.target = Target::Symbol(symbol);
            }
        }
    }

    fn add_source(&mut self, symbol: usize, source: Source) {
        self.analysis.symbols[symbol].sources.push(source);
    }

    fn statements(&mut self, statements: &[Stmt]) {
        for stmt in statements {
            self.statement(stmt);
        }
    }

    fn statement(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Expression(expr) | Stmt::Echo(expr) => self.expression(expr),
            Stmt::Var { name, initializer } => {
                if let Some(expr) = initializer {
                    self.expression(expr);
                }
                let symbol = self.declare(name, Kind::Variable);
                if let Some(expr) = initializer {
                    self.add_source(symbol, Source::Value(expr.clone()));
                }
            }
            Stmt::VarDestructure {
                names,
                is_dict,
                initializer,
            } => {
                self.expression(initializer);
                for (index, name) in names.iter().enumerate() {
                    let symbol = self.declare(name, Kind::Variable);
                    if !is_dict {
                        self.add_source(symbol, Source::Item(initializer.clone(), index));
                    }
                }
            }
            Stmt::Block(body) => self.in_scope(body, |this| this.statements(body)),
            Stmt::If {
                condition,
                then_branch,
                else_branch,
            } => {
                self.expression(condition);
                self.statement(then_branch);
                if let Some(branch) = else_branch {
                    self.statement(branch);
                }
            }
            Stmt::While { condition, body } => {
                self.expression(condition);
                self.statement(body);
            }
            Stmt::For {
                initializer,
                condition,
                increment,
                body,
            } => self.in_scope(&[], |this| {
                if let Some(stmt) = initializer {
                    this.statement(stmt);
                }
                this.expression(condition);
                if let Some(expr) = increment {
                    this.expression(expr);
                }
                this.statement(body);
            }),
            Stmt::ForIn {
                var_name,
                collection,
                body,
            } => {
                self.expression(collection);
                self.in_scope(&[], |this| {
                    let symbol = this.declare(var_name, Kind::Variable);
                    this.add_source(symbol, Source::ElementOf(collection.clone()));
                    this.statement(body);
                });
            }
            Stmt::Function {
                name, decorators, ..
            } => {
                let symbol = self.declare(name, Kind::Function);
                self.function_symbol(symbol, stmt, None);
                decorators.iter().for_each(|expr| self.expression(expr));
            }
            Stmt::Return { value, .. } => {
                if let Some(expr) = value {
                    self.expression(expr);
                }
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
                self.statement(try_branch);
                self.in_scope(&[], |this| {
                    let symbol = this.declare(exception_var, Kind::Variable);
                    this.add_source(symbol, Source::Caught);
                    this.statement(catch_branch);
                });
            }
            Stmt::Throw { value, .. } => self.expression(value),
            Stmt::Break { .. } | Stmt::Continue { .. } => {}
        }
    }

    fn function_symbol(&mut self, symbol: usize, stmt: &Stmt, class: Option<usize>) {
        let Stmt::Function {
            name,
            params,
            body,
            doc,
            is_property,
            is_async,
            ..
        } = stmt
        else {
            return;
        };
        let mut function = (self.analysis).make_function(&name.lexeme, params, body, *is_async);
        if class.is_some() {
            function.params.retain(|param| param.name != "self");
        }
        function.is_property = *is_property;
        function.position = Some(name.position);
        let target = &mut self.analysis.symbols[symbol];
        if doc.is_some() {
            target.doc = doc.clone();
        }
        function.doc = target.doc.clone();
        target.function = Some(Rc::new(function));
        self.function(params, body, class);
    }

    fn function(&mut self, params: &[Parameter], body: &[Stmt], class: Option<usize>) {
        for expr in params
            .iter()
            .filter_map(|param| param.default_value.as_ref())
        {
            self.expression(expr);
        }
        self.frames.push(Vec::new());
        self.in_scope(body, |this| {
            for param in params {
                let symbol = this.create(&param.name, Kind::Parameter);
                if let Some(scope) = this.scope() {
                    scope.ready.insert(param.name.lexeme.clone(), symbol);
                }
                this.refer(&param.name, Target::Symbol(symbol));
                let source = match (class, &param.default_value) {
                    (Some(class), _) if param.name.lexeme == "self" => Source::SelfOf(class),
                    (_, Some(expr)) => Source::Value(expr.clone()),
                    _ => continue,
                };
                this.add_source(symbol, source);
            }
            this.statements(body);
        });
        self.frames.pop();
    }

    fn class(
        &mut self,
        name: &Token,
        super_classes: &[Expr],
        methods: &[Stmt],
        class_variables: &[Stmt],
        doc: &Option<String>,
    ) {
        let class = self.declare(name, Kind::Class);
        super_classes.iter().for_each(|expr| self.expression(expr));
        let symbol = &mut self.analysis.symbols[class];
        symbol.superclasses = super_classes.to_vec();
        if doc.is_some() {
            symbol.doc = doc.clone();
        }

        self.classes.push(class);
        self.in_scope(&[], |this| {
            for stmt in class_variables {
                let (names, value) = match stmt {
                    Stmt::Var { name, initializer } => {
                        (std::slice::from_ref(name), initializer.as_ref())
                    }
                    Stmt::VarDestructure {
                        names, initializer, ..
                    } => (names.as_slice(), Some(initializer)),
                    _ => continue,
                };
                if let Some(expr) = value {
                    this.expression(expr);
                }
                for name in names {
                    let value = value.filter(|_| names.len() == 1).cloned();
                    this.field(class, name, value);
                }
            }
            let mut functions = Vec::new();
            for stmt in methods {
                if let Stmt::Function {
                    name, is_property, ..
                } = stmt
                {
                    let kind = if *is_property {
                        Kind::Property
                    } else {
                        Kind::Method
                    };
                    let symbol = this.create(name, kind);
                    this.analysis.symbols[symbol].owner = Some(class);
                    this.analysis.symbols[class].members.push(symbol);
                    this.refer(name, Target::Symbol(symbol));
                    functions.push((symbol, stmt));
                }
            }
            for (symbol, stmt) in functions {
                this.function_symbol(symbol, stmt, Some(class));
                if let Stmt::Function { decorators, .. } = stmt {
                    decorators.iter().for_each(|expr| this.expression(expr));
                }
            }
        });
        self.classes.pop();
    }

    fn field(&mut self, class: usize, name: &Token, value: Option<Expr>) {
        let symbols = &self.analysis.symbols;
        let members = &symbols[class].members;
        let existing = members
            .iter()
            .copied()
            .find(|&member| symbols[member].name == name.lexeme);
        let symbol = existing.unwrap_or_else(|| {
            let symbol = self.create(name, Kind::Field);
            self.analysis.symbols[symbol].owner = Some(class);
            self.analysis.symbols[class].members.push(symbol);
            symbol
        });
        self.refer(name, Target::Symbol(symbol));
        if let Some(expr) = value {
            self.add_source(symbol, Source::Value(expr));
        }
    }

    fn assign(&mut self, target: &Expr, value: Option<&Expr>) {
        match target {
            Expr::Variable { name } => {
                if let Some(symbol) = self.name(name)
                    && let Some(value) = value
                {
                    self.add_source(symbol, Source::Value(value.clone()));
                }
            }
            Expr::Get { object, name } => {
                self.expression(object);
                self.refer(name, Target::Member(object.as_ref().clone()));
                if let Expr::This { .. } = object.as_ref()
                    && let Some(class) = self.class_of_self()
                {
                    self.field(class, name, value.cloned());
                }
            }
            _ => self.expression(target),
        }
    }

    fn expression(&mut self, expr: &Expr) {
        match expr {
            Expr::Assign { name, value } => {
                self.expression(value);
                let target = Expr::Variable { name: name.clone() };
                self.assign(&target, Some(value));
                if self.resolve(&name.lexeme).is_none() {
                    let assigned = (name.lexeme.clone(), value.as_ref().clone());
                    self.analysis.undeclared.insert(name.position, assigned);
                }
            }
            Expr::MultiAssign { targets, values } => {
                values.iter().for_each(|expr| self.expression(expr));
                for (index, target) in targets.iter().enumerate() {
                    if let Expr::Variable { name } = target
                        && self.resolve(&name.lexeme).is_none()
                    {
                        self.declare(name, Kind::Variable);
                    }
                    let value = values.get(index).filter(|_| values.len() == targets.len());
                    self.assign(target, value);
                }
            }
            Expr::Set {
                object,
                name,
                value,
            } => {
                self.expression(value);
                let target = Expr::Get {
                    object: object.clone(),
                    name: name.clone(),
                };
                self.assign(&target, Some(value));
            }
            Expr::Binary { left, right, .. } | Expr::Logical { left, right, .. } => {
                self.expression(left);
                self.expression(right);
            }
            Expr::Await { value: right, .. }
            | Expr::Unary { right, .. }
            | Expr::Grouping(right) => self.expression(right),
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
            } => {
                self.expression(condition);
                self.expression(then_branch);
                self.expression(else_branch);
            }
            Expr::Call {
                callee, arguments, ..
            } => {
                self.expression(callee);
                for argument in arguments {
                    match argument {
                        Argument::Positional(value) => self.expression(value),
                        Argument::Keyword { name, value } => {
                            self.refer(name, Target::Keyword(callee.as_ref().clone()));
                            self.expression(value);
                        }
                    }
                }
            }
            Expr::Literal(_) => {}
            Expr::Variable { name } => {
                self.name(name);
            }
            // a method that doesn't list 'self' still has it
            Expr::This { keyword } => {
                if let Some(symbol) = self.resolve("self") {
                    self.refer(keyword, Target::Symbol(symbol));
                }
            }
            Expr::Get { object, name } => {
                self.expression(object);
                self.refer(name, Target::Member(object.as_ref().clone()));
            }
            Expr::Super { method, .. } => {
                if let Some(&class) = self.classes.last() {
                    self.refer(method, Target::Super(class));
                }
            }
            Expr::List { elements } | Expr::Interpolate { parts: elements } => {
                elements.iter().for_each(|expr| self.expression(expr));
            }
            Expr::ListComprehension {
                element,
                var_name,
                collection,
                guard,
            } => {
                self.expression(collection);
                self.in_scope(&[], |this| {
                    let symbol = this.declare(var_name, Kind::Variable);
                    this.add_source(symbol, Source::ElementOf(collection.as_ref().clone()));
                    this.expression(element);
                    if let Some(guard) = guard {
                        this.expression(guard);
                    }
                });
            }
            Expr::Dict { entries } => {
                for (key, value) in entries {
                    self.expression(key);
                    self.expression(value);
                }
            }
            Expr::Subscript { object, index, .. } => {
                self.expression(object);
                self.expression(index);
            }
            Expr::SubscriptAssign {
                object,
                index,
                value,
                ..
            } => {
                self.expression(object);
                self.expression(index);
                self.expression(value);
            }
            Expr::Slice { start, end, step } => {
                for part in [start, end, step].into_iter().flatten() {
                    self.expression(part);
                }
            }
            Expr::Lambda { params, body, .. } => self.function(params, body, None),
        }
    }
}
