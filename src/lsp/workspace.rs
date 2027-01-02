use super::{
    analysis::{Analysis, Kind, Reference, Source, Target},
    builtins::{Builtins, Item},
    types::{Function, Returns, Site, Type},
};
use crate::{
    interpreter::{compiler::binary_op, interpreter::operator_method},
    kyro::{BOOTSTRAP_SRC, Kyro},
    parser::{
        expr::{Argument, Expr},
        tokens::{Literal, Position, Token, TokenType},
    },
    stdlib,
};
use reqwest::Url;
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, HashSet},
    path::{Component, Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

pub const BOOTSTRAP: &str = "bootstrap.kyro";
const MAX_DEPTH: usize = 64;
const MAX_FILES: usize = 5000;

type Import = (Rc<str>, String);

struct Loaded {
    analysis: Rc<Analysis>,
    modified: Option<SystemTime>,
}

pub struct Document {
    pub uri: String,
    pub text: String,
}

pub struct Workspace {
    pub builtins: Builtins,
    pub roots: Vec<PathBuf>,
    pub open: HashMap<Rc<str>, Document>,
    bootstrap: Rc<Analysis>,
    loaded: RefCell<HashMap<Rc<str>, Loaded>>,
    checked: RefCell<HashSet<Rc<str>>>,
    modules: RefCell<HashMap<Import, Option<Rc<str>>>>,
    types: RefCell<HashMap<Site, Type>>,
    results: RefCell<HashMap<(Rc<str>, Position), Type>>,
    depth: Cell<usize>,
}

pub struct Member {
    pub name: String,
    pub kind: Kind,
    pub origin: Origin,
}

#[derive(Clone)]
pub enum Origin {
    Site(Site),
    Item(Item),
}

pub fn file_of_uri(uri: &str) -> Rc<str> {
    let path = Url::parse(uri).ok().and_then(|url| url.to_file_path().ok());
    path.map_or_else(|| Rc::from(uri), |path| file_of_path(&path))
}

pub fn file_of_path(path: &Path) -> Rc<str> {
    let path = std::path::absolute(path).unwrap_or(path.to_path_buf());
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                clean.pop();
            }
            _ => clean.push(part),
        }
    }
    let mut name = clean.to_string_lossy().replace('\\', "/");
    if name.as_bytes().get(1) == Some(&b':') {
        name[..1].make_ascii_uppercase();
    }
    Rc::from(name)
}

impl Workspace {
    pub fn new(kyro: &mut Kyro) -> Self {
        Self {
            builtins: Builtins::load(kyro),
            roots: Vec::new(),
            open: HashMap::new(),
            bootstrap: Rc::new(Analysis::new(Rc::from(BOOTSTRAP), BOOTSTRAP_SRC)),
            loaded: RefCell::default(),
            checked: RefCell::default(),
            modules: RefCell::default(),
            types: RefCell::default(),
            results: RefCell::default(),
            depth: Cell::new(0),
        }
    }

    pub fn uri_of(&self, file: &str) -> Option<String> {
        if let Some(document) = self.open.get(file) {
            return Some(document.uri.clone());
        }
        Url::from_file_path(file).ok().map(|url| url.to_string())
    }

    pub fn set_text(&mut self, uri: &str, text: String) {
        let file = file_of_uri(uri);
        let analysis = Rc::new(Analysis::new(file.clone(), &text));
        self.loaded.borrow_mut().insert(
            file.clone(),
            Loaded {
                analysis,
                modified: None,
            },
        );
        let uri = uri.to_string();
        self.open.insert(file, Document { uri, text });
        self.forget_types();
    }

    pub fn close(&mut self, uri: &str) {
        let file = file_of_uri(uri);
        self.open.remove(&file);
        self.loaded.borrow_mut().remove(&file);
        self.forget_types();
    }

    // files on the disk are compared with their loaded version once per message
    pub fn begin_message(&self) {
        self.checked.borrow_mut().clear();
        self.modules.borrow_mut().clear();
    }

    fn forget_types(&self) {
        self.types.borrow_mut().clear();
        self.results.borrow_mut().clear();
    }

    pub fn analysis(&self, file: &str) -> Option<Rc<Analysis>> {
        if file == BOOTSTRAP {
            return Some(self.bootstrap.clone());
        }
        let cached = |loaded: &Loaded| loaded.analysis.clone();
        if self.open.contains_key(file) || self.checked.borrow().contains(file) {
            return self.loaded.borrow().get(file).map(cached);
        }
        let file: Rc<str> = Rc::from(file);
        self.checked.borrow_mut().insert(file.clone());
        let modified = std::fs::metadata(&*file)
            .and_then(|data| data.modified())
            .ok();
        if let Some(loaded) = self.loaded.borrow().get(&file)
            && loaded.modified == modified
            && modified.is_some()
        {
            return Some(loaded.analysis.clone());
        }

        self.forget_types();
        self.loaded.borrow_mut().remove(&file);
        let text = std::fs::read_to_string(&*file).ok()?;
        let analysis = Rc::new(Analysis::new(file.clone(), &text));
        let loaded = Loaded {
            analysis: analysis.clone(),
            modified,
        };
        self.loaded.borrow_mut().insert(file, loaded);
        Some(analysis)
    }

    pub fn is_in_workspace(&self, file: &str) -> bool {
        let is_inside = |root: &PathBuf| {
            let inner = Path::new(file).strip_prefix(&*file_of_path(root));
            inner.is_ok_and(|inner| !inner.iter().any(|part| part == ".kyro"))
        };
        self.open.contains_key(file) || self.roots.iter().any(is_inside)
    }

    pub fn files(&self) -> Vec<Rc<str>> {
        let mut files: Vec<Rc<str>> = self.open.keys().cloned().collect();
        let mut folders = self.roots.clone();
        while let Some(folder) = folders.pop() {
            let Ok(entries) = std::fs::read_dir(folder) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                let name = entry.file_name().to_string_lossy().into_owned();
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    let is_ignored = matches!(name.as_str(), "target" | "node_modules");
                    if !is_ignored && !name.starts_with('.') {
                        folders.push(path);
                    }
                } else if (name.ends_with(".kyro") || name.ends_with(".ky"))
                    && files.len() < MAX_FILES
                {
                    files.push(file_of_path(&path));
                }
            }
        }
        files.sort();
        files.dedup();
        files
    }

    pub fn module(&self, name: &str, importer: &Rc<str>) -> Option<Type> {
        if let Some((name, _)) = stdlib::find_native_module(name) {
            return Some(Type::Native(name));
        }
        let key = (importer.clone(), name.to_string());
        if let Some(known) = self.modules.borrow().get(&key) {
            return known.clone().map(Type::File);
        }
        let file =
            stdlib::resolve_module_path(name, importer).map(|path| file_of_path(Path::new(&path)));
        self.modules.borrow_mut().insert(key, file.clone());
        file.map(Type::File)
    }

    pub fn global_class(&self, name: &str) -> Option<Site> {
        let symbol = *self.bootstrap.globals.get(name)?;
        Some(Site {
            file: self.bootstrap.file.clone(),
            symbol,
        })
    }

    pub fn global(&self, name: &str) -> Option<Origin> {
        let class = self.global_class(name).map(Origin::Site);
        class.or_else(|| self.builtins.globals.get(name).cloned().map(Origin::Item))
    }

    pub fn global_names(&self) -> impl Iterator<Item = &String> {
        let classes = self.bootstrap.globals.keys();
        classes.chain(self.builtins.globals.keys())
    }

    pub fn origin_type(&self, origin: &Origin) -> Type {
        match origin {
            Origin::Site(site) => self.symbol_type(site),
            Origin::Item(item) => item.r#type.clone(),
        }
    }

    pub fn symbol_type(&self, site: &Site) -> Type {
        if let Some(known) = self.types.borrow().get(site) {
            return known.clone();
        }
        let Some(analysis) = self.analysis(&site.file) else {
            return Type::Unknown;
        };
        let Some(symbol) = analysis.symbols.get(site.symbol) else {
            return Type::Unknown;
        };
        if symbol.kind == Kind::Class {
            return Type::Class(site.clone());
        }
        if let Some(function) = &symbol.function {
            return if symbol.kind == Kind::Property {
                self.result(function)
            } else {
                Type::Function(function.clone())
            };
        }

        // a symbol that depends on itself is unknown there
        self.types.borrow_mut().insert(site.clone(), Type::Unknown);
        let mut found = Type::Unknown;
        for source in &symbol.sources {
            let r#type = self.source_type(source, &analysis);
            if !r#type.is_unknown() {
                found = r#type;
                break;
            }
            if let Type::Nil = r#type {
                found = Type::Nil;
            }
        }
        self.types.borrow_mut().insert(site.clone(), found.clone());
        found
    }

    fn source_type(&self, source: &Source, analysis: &Analysis) -> Type {
        match source {
            Source::Value(expr) => self.infer(expr, analysis),
            Source::Item(Expr::List { elements }, index) => elements
                .get(*index)
                .map_or(Type::Unknown, |expr| self.infer(expr, analysis)),
            Source::Item(expr, _) | Source::ElementOf(expr) => match self.infer(expr, analysis) {
                Type::List(element) => *element,
                Type::Dict | Type::String => Type::String,
                _ => Type::Unknown,
            },
            Source::SelfOf(class) => Type::Instance(Site {
                file: analysis.file.clone(),
                symbol: *class,
            }),
            Source::Caught => self
                .global_class("Exception")
                .map_or(Type::Unknown, Type::Instance),
        }
    }

    pub fn result(&self, function: &Function) -> Type {
        let values = match &function.returns {
            Returns::Known(known) => return known.clone(),
            Returns::Values(values) => values,
        };
        let Some(analysis) = self.analysis(&function.file) else {
            return Type::Unknown;
        };
        let key = function.position.map(|at| (function.file.clone(), at));
        let known = key
            .as_ref()
            .and_then(|key| self.results.borrow().get(key).cloned());
        if let Some(known) = known {
            return known;
        }
        if let Some(key) = &key {
            let unknown = Type::Unknown;
            self.results.borrow_mut().insert(key.clone(), unknown);
        }

        let types = values.iter().map(|expr| self.infer(expr, &analysis));
        let types: Vec<_> = types.collect();
        let found = types.iter().find(|r#type| !r#type.is_unknown());
        let mut result = found.cloned().unwrap_or(match types.as_slice() {
            [] => Type::Nil,
            _ => Type::Unknown,
        });
        if function.is_async {
            result = Type::Task(Box::new(result));
        }
        if let Some(key) = key {
            self.results.borrow_mut().insert(key, result.clone());
        }
        result
    }

    pub fn infer(&self, expr: &Expr, analysis: &Analysis) -> Type {
        if self.depth.get() >= MAX_DEPTH {
            return Type::Unknown;
        }
        self.depth.set(self.depth.get() + 1);
        let r#type = self.infer_now(expr, analysis);
        self.depth.set(self.depth.get() - 1);
        r#type
    }

    fn infer_now(&self, expr: &Expr, analysis: &Analysis) -> Type {
        match expr {
            Expr::Literal(Literal::Number(_)) => Type::Number,
            Expr::Literal(Literal::String(_)) | Expr::Interpolate { .. } => Type::String,
            Expr::Literal(Literal::Bool(_)) => Type::Bool,
            Expr::Literal(Literal::Nil) => Type::Nil,
            Expr::Grouping(inner) => self.infer(inner, analysis),
            Expr::Assign { value, .. }
            | Expr::Set { value, .. }
            | Expr::SubscriptAssign { value, .. } => self.infer(value, analysis),
            Expr::Dict { .. } => Type::Dict,
            Expr::List { elements } => {
                let types = elements.iter().map(|expr| self.infer(expr, analysis));
                let known = types.into_iter().find(|r#type| !r#type.is_unknown());
                Type::list(known.unwrap_or(Type::Unknown))
            }
            Expr::ListComprehension { element, .. } => Type::list(self.infer(element, analysis)),
            Expr::Lambda {
                params,
                body,
                is_async,
            } => Type::Function(Rc::new(
                analysis.make_function("fn", params, body, *is_async),
            )),
            Expr::Variable { name } => {
                let origin = self.name_at(&name.lexeme, name.position, analysis);
                match origin {
                    Some(origin) => self.origin_type(&origin),
                    None => self.undeclared_type(name, analysis),
                }
            }
            Expr::This { keyword } => {
                let origin = self.name_at("self", keyword.position, analysis);
                let class = || {
                    Some(Type::Instance(Site {
                        file: analysis.file.clone(),
                        symbol: analysis.class_at(keyword.position)?,
                    }))
                };
                let found = origin.map(|origin| self.origin_type(&origin));
                found.or_else(class).unwrap_or(Type::Unknown)
            }
            Expr::Get { object, name } => {
                let object = self.infer(object, analysis);
                let member = self.member(&object, &name.lexeme);
                member.map_or(Type::Unknown, |origin| self.origin_type(&origin))
            }
            Expr::Super { method, .. } => analysis
                .class_at(method.position)
                .and_then(|class| self.super_member(class, &method.lexeme, analysis))
                .map_or(Type::Unknown, |origin| self.origin_type(&origin)),
            Expr::Await { value, .. } => match self.infer(value, analysis) {
                Type::Task(result) => *result,
                other => other,
            },
            Expr::Unary { operator, right } => match operator.r#type {
                TokenType::Bang => Type::Bool,
                TokenType::Tilde => Type::Number,
                _ => self.infer(right, analysis),
            },
            Expr::Logical { left, right, .. } => {
                let left = self.infer(left, analysis);
                if left.is_unknown() {
                    self.infer(right, analysis)
                } else {
                    left
                }
            }
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                let then = self.infer(then_branch, analysis);
                if then.is_unknown() {
                    self.infer(else_branch, analysis)
                } else {
                    then
                }
            }
            Expr::Binary {
                left,
                operator,
                right,
            } => {
                let left = self.infer(left, analysis);
                if let Type::Instance(_) = left {
                    let method = operator_method(binary_op(&operator.r#type));
                    if let Some(Origin::Site(site)) = self.member(&left, method)
                        && let Type::Function(function) = self.symbol_type(&site)
                    {
                        return self.result(&function);
                    }
                }
                match operator.r#type {
                    TokenType::Greater
                    | TokenType::GreaterEqual
                    | TokenType::Less
                    | TokenType::LessEqual
                    | TokenType::EqualEqual
                    | TokenType::BangEqual => Type::Bool,
                    TokenType::Plus => match left {
                        Type::Unknown => match self.infer(right, analysis) {
                            Type::String => Type::String,
                            _ => Type::Unknown,
                        },
                        known => known,
                    },
                    _ => left,
                }
            }
            Expr::Subscript { object, index, .. } => {
                let object = self.infer(object, analysis);
                match (&object, index.as_ref()) {
                    (Type::List(_) | Type::String, Expr::Slice { .. }) => object,
                    (Type::List(element), _) => element.as_ref().clone(),
                    (Type::String, _) => Type::String,
                    (Type::Instance(_), _) => match self.member(&object, "__getitem__") {
                        Some(origin) => self.call_result(&self.origin_type(&origin)),
                        None => Type::Unknown,
                    },
                    _ => Type::Unknown,
                }
            }
            Expr::Call {
                callee, arguments, ..
            } => self.call_type(callee, arguments, analysis),
            Expr::MultiAssign { .. } | Expr::Slice { .. } => Type::Unknown,
        }
    }

    fn undeclared_type(&self, name: &Token, analysis: &Analysis) -> Type {
        let before = analysis.undeclared.range(..name.position).rev();
        for (&position, (other, value)) in before {
            if *other != name.lexeme {
                continue;
            }
            let key = (analysis.file.clone(), position);
            let known = self.results.borrow().get(&key).cloned();
            let found = known.unwrap_or_else(|| {
                let unknown = Type::Unknown;
                self.results.borrow_mut().insert(key.clone(), unknown);
                let found = self.infer(value, analysis);
                self.results.borrow_mut().insert(key, found.clone());
                found
            });
            if !found.is_unknown() {
                return found;
            }
        }
        Type::Unknown
    }

    fn call_type(&self, callee: &Expr, arguments: &[Argument], analysis: &Analysis) -> Type {
        if let Expr::Variable { name } = callee
            && name.lexeme == "use"
        {
            return match arguments {
                [Argument::Positional(Expr::Literal(Literal::String(module)))] => {
                    let module = self.module(module, &analysis.file);
                    module.unwrap_or(Type::Unknown)
                }
                _ => Type::Unknown,
            };
        }
        if let Expr::Get { object, name } = callee
            && let list @ Type::List(_) = self.infer(object, analysis)
        {
            match (name.lexeme.as_str(), list, arguments) {
                ("map", _, [Argument::Positional(mapper)]) => {
                    let mapper = self.infer(mapper, analysis);
                    return Type::list(self.call_result(&mapper));
                }
                ("filter" | "slice", list, _) => return list,
                ("pop" | "remove", Type::List(element), _) => return *element,
                _ => {}
            }
        }
        self.call_result(&self.infer(callee, analysis))
    }

    fn call_result(&self, callee: &Type) -> Type {
        match callee {
            Type::Class(site) => Type::Instance(site.clone()),
            Type::Function(function) => self.result(function),
            Type::Instance(_) => match self.member(callee, "__call__") {
                Some(origin) => match self.origin_type(&origin) {
                    Type::Function(function) => self.result(&function),
                    _ => Type::Unknown,
                },
                None => Type::Unknown,
            },
            _ => Type::Unknown,
        }
    }

    pub fn callable(&self, callee: &Type) -> Option<Rc<Function>> {
        match callee {
            Type::Function(function) => Some(function.clone()),
            Type::Class(site) => {
                let name = self.symbol_name(site);
                let init = self.member(&Type::Instance(site.clone()), "__init__");
                let init = init.map(|origin| self.origin_type(&origin));
                let mut function = match init {
                    Some(Type::Function(function)) => function.as_ref().clone(),
                    _ => Function::default(),
                };
                function.name = name;
                function.doc = function.doc.or_else(|| {
                    let analysis = self.analysis(&site.file)?;
                    analysis.symbols.get(site.symbol)?.doc.clone()
                });
                Some(Rc::new(function))
            }
            _ => None,
        }
    }

    pub fn symbol_name(&self, site: &Site) -> String {
        let analysis = self.analysis(&site.file);
        let symbol = analysis.as_ref().and_then(|a| a.symbols.get(site.symbol));
        symbol.map_or(String::new(), |symbol| symbol.name.clone())
    }

    // the name as it is understood at a position, which may be in code that doesn't parse yet
    pub fn name_at(&self, name: &str, position: Position, analysis: &Analysis) -> Option<Origin> {
        let known = analysis.references.get(&position).and_then(|reference| {
            let is_same = reference.token.lexeme == name;
            match reference.target {
                Target::Symbol(symbol) if is_same => Some(symbol),
                _ => None,
            }
        });
        let visible = || {
            let mut visible = analysis.visible(position).into_iter();
            visible.find(|&index| analysis.symbols[index].name == name)
        };
        match known.or_else(visible) {
            Some(symbol) => Some(Origin::Site(Site {
                file: analysis.file.clone(),
                symbol,
            })),
            None => self.global(name),
        }
    }

    pub fn superclasses(&self, site: &Site) -> Vec<Site> {
        let Some(analysis) = self.analysis(&site.file) else {
            return Vec::new();
        };
        let Some(symbol) = analysis.symbols.get(site.symbol) else {
            return Vec::new();
        };
        let types = (symbol.superclasses.iter()).map(|expr| self.infer(expr, &analysis));
        types
            .filter_map(|r#type| match r#type {
                Type::Class(class) => Some(class),
                _ => None,
            })
            .collect()
    }

    // a class followed by everything it inherits from, in the order members are looked up
    pub fn ancestry(&self, site: &Site) -> Vec<Site> {
        fn visit(workspace: &Workspace, site: &Site, found: &mut Vec<Site>) {
            if !found.contains(site) {
                found.push(site.clone());
                for class in workspace.superclasses(site) {
                    visit(workspace, &class, found);
                }
            }
        }
        let mut found = Vec::new();
        visit(self, site, &mut found);
        found
    }

    pub fn own_member(&self, class: &Site, name: &str) -> Option<Site> {
        let analysis = self.analysis(&class.file)?;
        let members = &analysis.symbols.get(class.symbol)?.members;
        let find = |member: &&usize| analysis.symbols[**member].name == name;
        let symbol = *members.iter().find(find)?;
        Some(Site {
            file: class.file.clone(),
            symbol,
        })
    }

    pub fn super_member(&self, class: usize, name: &str, analysis: &Analysis) -> Option<Origin> {
        let class = Site {
            file: analysis.file.clone(),
            symbol: class,
        };
        let mut classes = self.ancestry(&class).into_iter().skip(1);
        let site = classes.find_map(|class| self.own_member(&class, name))?;
        Some(Origin::Site(site))
    }

    fn items(&self, r#type: &Type) -> &[Item] {
        let items = match r#type {
            Type::List(_) => self.builtins.primitives.get("List"),
            Type::Dict => self.builtins.primitives.get("Dict"),
            Type::String => self.builtins.primitives.get("String"),
            Type::Number => self.builtins.primitives.get("Number"),
            Type::Task(_) => self.builtins.primitives.get("Task"),
            Type::Object(name) => self.builtins.objects.get(name),
            Type::Native(module) => return &self.builtins.modules[module].items,
            _ => None,
        };
        items.map_or(&[], Vec::as_slice)
    }

    pub fn member(&self, object: &Type, name: &str) -> Option<Origin> {
        match object {
            Type::File(file) => {
                let symbol = *self.analysis(file)?.globals.get(name)?;
                let file = file.clone();
                Some(Origin::Site(Site { file, symbol }))
            }
            Type::Instance(class) | Type::Class(class) => {
                if name == "__class__" {
                    return None;
                }
                let classes = self.ancestry(class);
                let site = classes
                    .iter()
                    .find_map(|class| self.own_member(class, name))?;
                Some(Origin::Site(site))
            }
            _ => {
                let item = self.items(object).iter().find(|item| item.name == name)?;
                Some(Origin::Item(item.clone()))
            }
        }
    }

    pub fn members(&self, object: &Type) -> Vec<Member> {
        let mut members = Vec::new();
        let mut add = |file: &Rc<str>, symbol: usize, analysis: &Analysis| {
            let name = analysis.symbols[symbol].name.clone();
            if members.iter().any(|member: &Member| member.name == name) {
                return;
            }
            members.push(Member {
                name,
                kind: analysis.symbols[symbol].kind,
                origin: Origin::Site(Site {
                    file: file.clone(),
                    symbol,
                }),
            });
        };
        match object {
            Type::File(file) => {
                if let Some(analysis) = self.analysis(file) {
                    for &symbol in analysis.globals.values() {
                        add(file, symbol, &analysis);
                    }
                }
            }
            Type::Instance(class) | Type::Class(class) => {
                for class in self.ancestry(class) {
                    if let Some(analysis) = self.analysis(&class.file) {
                        for &symbol in &analysis.symbols[class.symbol].members {
                            let is_field = analysis.symbols[symbol].kind == Kind::Field;
                            let is_on_class = analysis.symbols[symbol].range.0
                                != analysis.symbols[symbol].token.position;
                            if matches!(object, Type::Instance(_)) || !is_field || is_on_class {
                                add(&class.file, symbol, &analysis);
                            }
                        }
                    }
                }
            }
            _ => {
                let items = self.items(object).iter();
                members = items
                    .map(|item| Member {
                        name: item.name.clone(),
                        kind: match item.r#type {
                            Type::Function(_) if matches!(object, Type::Native(_)) => {
                                Kind::Function
                            }
                            Type::Function(_) => Kind::Method,
                            _ => Kind::Field,
                        },
                        origin: Origin::Item(item.clone()),
                    })
                    .collect();
            }
        }
        members
    }

    pub fn resolve(&self, reference: &Reference, analysis: &Analysis) -> Option<Origin> {
        let name = &reference.token.lexeme;
        match &reference.target {
            Target::Symbol(symbol) => Some(Origin::Site(Site {
                file: analysis.file.clone(),
                symbol: *symbol,
            })),
            Target::Unresolved => self.global(name),
            Target::Member(object) => self.member(&self.infer(object, analysis), name),
            Target::Super(class) => self.super_member(*class, name, analysis),
            Target::Keyword(callee) => {
                let function = self.callable(&self.infer(callee, analysis))?;
                let position = function.position?;
                if !function.params.iter().any(|param| param.name == *name) {
                    return None;
                }
                let owner = self.analysis(&function.file)?;
                let is_param = |symbol: &super::analysis::Symbol| {
                    symbol.kind == Kind::Parameter
                        && symbol.name == *name
                        && symbol.token.position > position
                };
                let symbol = (0..owner.symbols.len())
                    .filter(|&index| is_param(&owner.symbols[index]))
                    .min_by_key(|&index| owner.symbols[index].token.position)?;
                let file = function.file.clone();
                Some(Origin::Site(Site { file, symbol }))
            }
        }
    }

    // methods that override each other count as one, which is named by the topmost of them
    pub fn canonical(&self, site: &Site) -> Site {
        let owner = self.analysis(&site.file).and_then(|analysis| {
            let symbol = &analysis.symbols[site.symbol];
            Some((symbol.owner?, symbol.name.clone()))
        });
        let Some((owner, name)) = owner else {
            return site.clone();
        };
        let class = Site {
            file: site.file.clone(),
            symbol: owner,
        };
        let classes = self.ancestry(&class);
        let topmost = classes.iter().rev();
        let mut found = topmost.filter_map(|class| self.own_member(class, &name));
        found.next().unwrap_or(site.clone())
    }
}
