use super::{
    analysis::{Analysis, Kind, Range, Target, end_of},
    cursor::{self, Place},
    types::{Function, Site, Type},
    workspace::{Origin, Workspace, file_of_path},
};
use crate::{
    parser::{
        scanner::Scanner,
        tokens::{Literal, Position, Token, TokenType},
    },
    project::{Libraries, Project, library_folder, library_hint},
};
use serde_json::{Value as Json, json};
use std::{path::Path, rc::Rc};

const KEYWORDS: [&str; 25] = [
    "and", "async", "await", "break", "catch", "class", "continue", "echo", "else", "false", "fn",
    "for", "if", "in", "nil", "or", "property", "return", "super", "throw", "true", "try", "var",
    "while", "self",
];

const MAX_SYMBOLS: usize = 500;

fn severity(is_error: bool) -> u8 {
    if is_error { 1 } else { 2 }
}

impl Analysis {
    pub fn editor_position(&self, position: &Json) -> Position {
        let line = position["line"].as_u64().unwrap_or(0) as u32 + 1;
        let character = position["character"].as_u64().unwrap_or(0) as usize;
        let mut units = 0;
        let chars = self.line(line).iter();
        let before = chars.take_while(|c| {
            units += c.len_utf16();
            units <= character
        });
        Position {
            line,
            column: before.count() as u32,
        }
    }

    pub fn to_editor(&self, position: Position) -> Json {
        let position = position.min(self.end());
        let line = self.line(position.line);
        let before = &line[..line.len().min(position.column as usize)];
        let character: usize = before.iter().map(|c| c.len_utf16()).sum();
        json!({"line": position.line.saturating_sub(1), "character": character})
    }

    pub fn range_to_editor(&self, (start, end): Range) -> Json {
        json!({"start": self.to_editor(start), "end": self.to_editor(end)})
    }

    fn token_to_editor(&self, token: &Token) -> Json {
        self.range_to_editor((token.position, end_of(token)))
    }
}

fn symbol_kind(kind: Kind, name: &str) -> u8 {
    match kind {
        Kind::Class => 5,
        Kind::Method if name == "__init__" => 9,
        Kind::Method => 6,
        Kind::Property => 7,
        Kind::Field => 8,
        Kind::Function => 12,
        Kind::Variable | Kind::Parameter => 13,
    }
}

fn completion_kind(kind: Kind, r#type: &Type) -> u8 {
    match (kind, r#type) {
        (_, Type::File(_) | Type::Native(_)) => 9,
        (Kind::Class, _) => 7,
        (Kind::Method, _) => 2,
        (Kind::Property, _) => 10,
        (Kind::Function, _) | (Kind::Variable, Type::Function(_)) => 3,
        (Kind::Field, _) => 5,
        (Kind::Variable | Kind::Parameter, _) => 6,
    }
}

fn is_name(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && Scanner::keyword(text).is_none()
}

impl Workspace {
    fn describe_type(&self, r#type: &Type) -> Option<String> {
        Some(match r#type {
            Type::Unknown => return None,
            Type::Nil => "Nil".to_string(),
            Type::Bool => "Bool".to_string(),
            Type::Number => "Number".to_string(),
            Type::String => "String".to_string(),
            Type::Dict => "Dict".to_string(),
            Type::List(element) => match self.describe_type(element) {
                Some(element) => format!("List of {element}"),
                None => "List".to_string(),
            },
            Type::Task(result) => match self.describe_type(result) {
                Some(result) => format!("Task of {result}"),
                None => "Task".to_string(),
            },
            Type::File(file) => {
                let name = library_name(file);
                let short = || file.rsplit('/').next().unwrap_or(file).to_string();
                format!("module {}", name.unwrap_or_else(short))
            }
            Type::Native(name) => format!("module {name}"),
            Type::Class(site) => format!("class {}", self.symbol_name(site)),
            Type::Instance(site) => self.symbol_name(site),
            Type::Object(name) => name.clone(),
            Type::Function(function) => describe_function(function),
        })
    }

    fn module_doc(&self, r#type: &Type) -> Option<String> {
        match r#type {
            Type::File(file) => self.analysis(file)?.doc.clone(),
            Type::Native(name) => self.builtins.modules.get(name)?.doc.clone(),
            _ => None,
        }
    }

    fn describe(&self, origin: &Origin) -> (String, Option<String>) {
        let r#type = self.origin_type(origin);
        let site = match origin {
            Origin::Item(item) => {
                let text = match &r#type {
                    Type::Function(function) => describe_function(function),
                    known => match self.describe_type(known) {
                        Some(known) => format!("{}: {known}", item.name),
                        None => item.name.clone(),
                    },
                };
                return (text, item.doc.clone());
            }
            Origin::Site(site) => site,
        };
        let Some(analysis) = self.analysis(&site.file) else {
            return Default::default();
        };
        let symbol = &analysis.symbols[site.symbol];
        let owner = symbol
            .owner
            .map(|owner| analysis.symbols[owner].name.as_str());
        let name = match owner {
            Some(owner) => format!("{owner}.{}", symbol.name),
            None => symbol.name.clone(),
        };
        let doc = symbol.doc.clone().or_else(|| match &r#type {
            Type::Function(function) if symbol.function.is_none() => function.doc.clone(),
            _ => None,
        });
        let doc = doc.or_else(|| {
            let module = library_name(&site.file)?;
            let package = module.split('/').next()?;
            self.builtins.library_doc(package, &name)
        });

        let text = match (symbol.kind, &symbol.function, &r#type) {
            (Kind::Class, ..) => {
                let parents = self.superclasses(site);
                let parents: Vec<_> = parents.iter().map(|site| self.symbol_name(site)).collect();
                let constructor = self.callable(&r#type);
                let constructor = constructor.map_or(name.clone(), |f| f.signature());
                match parents.join(", ") {
                    none if none.is_empty() => format!("class {name}\n{constructor}"),
                    parents => format!("class {name} < {parents}\n{constructor}"),
                }
            }
            (Kind::Property, _, known) => match self.describe_type(known) {
                Some(known) => format!("property {name}: {known}"),
                None => format!("property {name}"),
            },
            (_, Some(function), _) => {
                let mut function = function.as_ref().clone();
                function.name = name;
                describe_function(&function)
            }
            (_, None, Type::Function(function)) => {
                let mut renamed = function.as_ref().clone();
                renamed.name = name;
                return (describe_function(&renamed), doc);
            }
            (_, None, known) => {
                let word = match symbol.kind {
                    Kind::Parameter => "(parameter) ",
                    Kind::Field => "(field) ",
                    _ => "var ",
                };
                let doc = doc.or_else(|| self.module_doc(known));
                let text = match self.describe_type(known) {
                    Some(known) => format!("{word}{name}: {known}"),
                    None => format!("{word}{name}"),
                };
                return (text, doc);
            }
        };
        (text, doc)
    }

    fn markdown(&self, origin: &Origin) -> String {
        let (text, doc) = self.describe(origin);
        let code = format!("```kyro\n{text}\n```");
        match doc {
            Some(doc) => format!("{code}\n\n{}", doc.trim()),
            None => code,
        }
    }

    // the module in `use("...")` at this position
    fn import_at(&self, analysis: &Analysis, position: Position) -> Option<Type> {
        let index = analysis.token_at(position)?;
        let token = &analysis.tokens[index];
        let is_import = index >= 2
            && analysis.tokens[index - 1].r#type == TokenType::LeftParen
            && analysis.tokens[index - 2].lexeme == "use";
        match &token.literal {
            Some(Literal::String(name)) if is_import => self.module(name, &analysis.file),
            _ => None,
        }
    }

    pub fn hover(&self, analysis: &Analysis, position: Position) -> Option<Json> {
        if let Some(module) = self.import_at(analysis, position) {
            let title = self.describe_type(&module)?;
            let doc = self.module_doc(&module).unwrap_or_default();
            let value = format!("```kyro\n{title}\n```\n\n{doc}");
            return Some(json!({"contents": {"kind": "markdown", "value": value}}));
        }
        let reference = analysis.reference_at(position)?;
        let origin = self.resolve(reference, analysis)?;
        Some(json!({
            "contents": {"kind": "markdown", "value": self.markdown(&origin)},
            "range": analysis.token_to_editor(&reference.token),
        }))
    }

    fn location(&self, file: &str, range: Json) -> Option<Json> {
        Some(json!({"uri": self.uri_of(file)?, "range": range}))
    }

    pub fn definition(&self, analysis: &Analysis, position: Position) -> Option<Json> {
        if let Some(Type::File(file)) = self.import_at(analysis, position) {
            let start = json!({"line": 0, "character": 0});
            return self.location(&file, json!({"start": start, "end": start}));
        }
        let site = self.site_at(analysis, position)?;
        let target = self.analysis(&site.file)?;
        let range = target.token_to_editor(&target.symbols[site.symbol].token);
        self.location(&site.file, range)
    }

    fn site_at(&self, analysis: &Analysis, position: Position) -> Option<Site> {
        let reference = analysis.reference_at(position)?;
        match self.resolve(reference, analysis)? {
            Origin::Site(site) => Some(site),
            Origin::Item(_) => None,
        }
    }

    // uses of a symbol, and uses of the same name on values of an unknown type
    fn uses(&self, site: &Site, files: &[Rc<str>]) -> (Vec<Use>, Vec<Use>) {
        let wanted = self.canonical(site);
        let name = self.symbol_name(site);
        let (mut found, mut unclear) = (Vec::new(), Vec::new());
        for file in files {
            let Some(analysis) = self.analysis(file) else {
                continue;
            };
            let references = analysis.references.values();
            for reference in references.filter(|reference| reference.token.lexeme == name) {
                let place = Use {
                    analysis: analysis.clone(),
                    token: reference.token.clone(),
                    is_name: matches!(reference.target, Target::Symbol(_)),
                    is_keyword: matches!(reference.target, Target::Keyword(_)),
                };
                match self.resolve(reference, &analysis) {
                    Some(Origin::Site(site)) => {
                        if self.canonical(&site) == wanted {
                            found.push(place);
                        }
                    }
                    Some(Origin::Item(_)) => {}
                    None => {
                        let (Target::Member(owner) | Target::Keyword(owner)) = &reference.target
                        else {
                            continue;
                        };
                        if self.infer(owner, &analysis).is_unknown() {
                            unclear.push(place);
                        }
                    }
                }
            }
        }
        (found, unclear)
    }

    fn files_with(&self, site: &Site) -> Vec<Rc<str>> {
        let mut files = self.files();
        if !files.contains(&site.file) {
            files.push(site.file.clone());
        }
        files
    }

    pub fn references(
        &self,
        analysis: &Analysis,
        position: Position,
        with_declaration: bool,
    ) -> Option<Json> {
        let site = self.site_at(analysis, position)?;
        let declaration = self.analysis(&site.file)?.symbols[site.symbol]
            .token
            .position;
        let (uses, _) = self.uses(&site, &self.files_with(&site));
        let locations = uses.iter().filter_map(|place| {
            let is_declaration =
                place.analysis.file == site.file && place.token.position == declaration;
            if is_declaration && !with_declaration {
                return None;
            }
            self.location(&place.analysis.file, place.range())
        });
        Some(locations.collect())
    }

    pub fn highlights(&self, analysis: &Analysis, position: Position) -> Option<Json> {
        let site = self.site_at(analysis, position)?;
        let (uses, _) = self.uses(&site, std::slice::from_ref(&analysis.file));
        Some(
            uses.iter()
                .map(|place| json!({"range": place.range()}))
                .collect(),
        )
    }

    pub fn prepare_rename(&self, analysis: &Analysis, position: Position) -> Result<Json, String> {
        let site = self.renameable(analysis, position)?;
        let reference = analysis
            .reference_at(position)
            .ok_or("Nothing to rename here.")?;
        Ok(json!({
            "range": analysis.token_to_editor(&reference.token),
            "placeholder": self.symbol_name(&site),
        }))
    }

    fn renameable(&self, analysis: &Analysis, position: Position) -> Result<Site, String> {
        let reference = analysis
            .reference_at(position)
            .ok_or("Nothing to rename here.")?;
        let site = match self.resolve(reference, analysis) {
            Some(Origin::Site(site)) => site,
            Some(Origin::Item(_)) => return Err("Built-in names can't be renamed.".to_string()),
            None => return Err("Can't tell what this name refers to.".to_string()),
        };
        let name = self.symbol_name(&site);
        if name == "self" || name.starts_with("__") && name.ends_with("__") {
            return Err(format!(
                "'{name}' has a special meaning and can't be renamed."
            ));
        }
        if !self.is_in_workspace(&self.canonical(&site).file) {
            return Err(format!("'{name}' is defined outside of this workspace."));
        }
        Ok(site)
    }

    pub fn rename(
        &self,
        analysis: &Analysis,
        position: Position,
        new_name: &str,
    ) -> Result<Json, String> {
        let site = self.renameable(analysis, position)?;
        if !is_name(new_name) {
            return Err(format!("'{new_name}' isn't a valid name."));
        }
        let old_name = self.symbol_name(&site);
        let (uses, unclear) = self.uses(&site, &self.files_with(&site));
        for place in &uses {
            let file = &place.analysis.file;
            if place.analysis.is_broken {
                return Err(format!("Fix the syntax errors in {file} first."));
            }
            if !self.is_in_workspace(file) {
                return Err(format!("'{old_name}' is used outside of this workspace."));
            }
        }

        let owner = self.analysis(&site.file).ok_or("The file can't be read.")?;
        let symbol = &owner.symbols[site.symbol];
        if let Some(class) = symbol.owner {
            let class = Site {
                file: site.file.clone(),
                symbol: class,
            };
            if self.member(&Type::Instance(class), new_name).is_some() {
                return Err(format!("The class already has a member '{new_name}'."));
            }
        } else {
            let is_taken = |place: &Use| {
                let visible = place.analysis.visible(place.token.position);
                let mut names = visible.iter().map(|&i| &place.analysis.symbols[i].name);
                place.is_name && names.any(|name| name == new_name)
            };
            let (start, end) = symbol.extent;
            let is_hidden = owner.symbols.iter().any(|other| {
                let at = other.token.position;
                other.name == new_name && other.owner.is_none() && start <= at && at <= end
            });
            let hides_builtin = owner.references.values().any(|reference| {
                matches!(reference.target, Target::Unresolved) && reference.token.lexeme == new_name
            });
            if is_hidden || hides_builtin || uses.iter().any(is_taken) {
                return Err(format!("The name '{new_name}' is already used here."));
            }
        }

        // changing only some of the uses would break the code
        let is_risky = |place: &&Use| match symbol.owner {
            Some(_) => !place.is_keyword,
            None => symbol.kind == Kind::Parameter && place.is_keyword,
        };
        let risky: Vec<_> = unclear.iter().filter(is_risky).collect();
        if let [first, ..] = risky.as_slice() {
            return Err(format!(
                "Can't rename '{old_name}' safely, as {} use(s) have an unknown type, such as {}.",
                risky.len(),
                first.token.location()
            ));
        }

        let mut changes = serde_json::Map::new();
        for place in &uses {
            let Some(uri) = self.uri_of(&place.analysis.file) else {
                continue;
            };
            let edits = changes.entry(uri).or_insert_with(|| json!([]));
            if let Some(edits) = edits.as_array_mut() {
                edits.push(json!({"range": place.range(), "newText": new_name}));
            }
        }
        Ok(json!({"changes": changes}))
    }

    pub fn document_symbols(&self, analysis: &Analysis) -> Json {
        let entry = |index: usize, children: Vec<Json>| {
            let symbol = &analysis.symbols[index];
            let function = symbol.function.as_ref();
            json!({
                "name": symbol.name,
                "detail": function.map_or(String::new(), |f| format!("({})", f.labels().join(", "))),
                "kind": symbol_kind(symbol.kind, &symbol.name),
                "range": analysis.range_to_editor(symbol.range),
                "selectionRange": analysis.token_to_editor(&symbol.token),
                "children": children,
            })
        };
        let is_shown = |index: &usize| analysis.symbols[*index].is_global;
        (0..analysis.symbols.len())
            .filter(is_shown)
            .map(|index| {
                let members = analysis.symbols[index].members.iter();
                entry(
                    index,
                    members.map(|&member| entry(member, vec![])).collect(),
                )
            })
            .collect()
    }

    pub fn workspace_symbols(&self, query: &str) -> Json {
        let query = query.to_lowercase();
        let mut found = Vec::new();
        for file in self.files() {
            let Some(analysis) = self.analysis(&file) else {
                continue;
            };
            for symbol in &analysis.symbols {
                let is_shown = symbol.is_global || symbol.owner.is_some();
                if !is_shown || !symbol.name.to_lowercase().contains(&query) {
                    continue;
                }
                let owner = symbol.owner.map(|owner| &analysis.symbols[owner].name);
                let range = analysis.token_to_editor(&symbol.token);
                found.push(json!({
                    "name": symbol.name,
                    "kind": symbol_kind(symbol.kind, &symbol.name),
                    "containerName": owner,
                    "location": self.location(&file, range),
                }));
                if found.len() >= MAX_SYMBOLS {
                    return Json::Array(found);
                }
            }
        }
        Json::Array(found)
    }

    pub fn diagnostics(&self, analysis: &Analysis) -> Json {
        let diagnostic = |token: &Token, message: &str, is_error: bool| {
            json!({
                "range": analysis.token_to_editor(token),
                "severity": severity(is_error),
                "source": "kyro",
                "message": message,
            })
        };
        let errors = analysis.errors.iter();
        let mut found: Vec<_> = errors
            .map(|(token, message)| diagnostic(token, message, true))
            .collect();
        if analysis.is_broken {
            return Json::Array(found);
        }

        for reference in analysis.references.values() {
            let mut errors = analysis.errors.iter();
            if errors.any(|(token, _)| token.position == reference.token.position) {
                continue;
            }
            let name = &reference.token.lexeme;
            match &reference.target {
                Target::Unresolved if self.global(name).is_none() => {
                    let position = reference.token.position;
                    let hint = match analysis.undeclared.contains_key(&position) {
                        true => " Use 'var' to declare it.",
                        false => "",
                    };
                    let message = format!("Undefined variable '{name}'.{hint}");
                    found.push(diagnostic(&reference.token, &message, false));
                }
                Target::Member(object) => {
                    let module = self.infer(object, analysis);
                    let is_complete = match &module {
                        Type::Native(_) => true,
                        Type::File(file) => {
                            self.analysis(file).is_some_and(|module| !module.is_broken)
                        }
                        _ => false,
                    };
                    let is_special = name.starts_with("__");
                    if is_complete && !is_special && self.member(&module, name).is_none() {
                        let module = self.describe_type(&module).unwrap_or_default();
                        let message = format!("Undefined property '{name}' in {module}.");
                        found.push(diagnostic(&reference.token, &message, false));
                    }
                }
                _ => {}
            }
        }
        let libraries = libraries_of(&analysis.file);
        for window in analysis.tokens.windows(4) {
            if let [name, paren, module, end] = window
                && name.lexeme == "use"
                && name.r#type == TokenType::Identifier
                && paren.r#type == TokenType::LeftParen
                && end.r#type == TokenType::RightParen
                && let Some(Literal::String(path)) = &module.literal
                && !path.contains("${")
            {
                let problem = libraries.problem(path, &analysis.file);
                let missing = || {
                    let is_missing = self.module(path, &analysis.file).is_none();
                    let hint = library_hint(path, &analysis.file);
                    is_missing.then(|| format!("Module '{path}' not found.{hint}"))
                };
                let Some(message) = problem.or_else(missing) else {
                    continue;
                };
                found.push(diagnostic(module, &message, false));
            }
        }
        Json::Array(found)
    }

    pub fn signature_help(&self, analysis: &Analysis, position: Position) -> Option<Json> {
        let offset = analysis.offset(position);
        let start = match cursor::place(&analysis.chars, offset) {
            Place::Code(start) => start,
            // an argument that is a string
            Place::Text(start) => {
                let tokens = cursor::tokens_before(analysis, 0, start.saturating_sub(1));
                return self.signature(analysis, &tokens);
            }
            Place::Comment => return None,
        };
        let tokens = cursor::tokens_before(analysis, start, offset);
        self.signature(analysis, &tokens)
    }

    fn signature(&self, analysis: &Analysis, tokens: &[Token]) -> Option<Json> {
        let call = cursor::enclosing_call(tokens).filter(|call| !call.is_declaration)?;
        let callee = self.infer(&cursor::parse(&call.callee)?, analysis);
        let function = self.callable(&callee)?;

        let mut label = format!("{}(", function.name);
        let doc = function.doc.clone().unwrap_or_default();
        let mut parameters = Vec::new();
        for (index, text) in function.labels().iter().enumerate() {
            if index > 0 {
                label.push_str(", ");
            }
            let start = label.encode_utf16().count();
            label.push_str(text);
            let mut parameter = json!({"label": [start, label.encode_utf16().count()]});
            if let Some(text) = parameter_doc(&doc, &function.params[index].name) {
                parameter["documentation"] = json!({"kind": "markdown", "value": text});
            }
            parameters.push(parameter);
        }
        label.push(')');
        let named = call.keyword.and_then(|name| {
            let mut params = function.params.iter();
            params.position(|param| param.name == name)
        });
        let summary = doc.split("\n\n").next().unwrap_or_default();
        Some(json!({
            "signatures": [{
                "label": label,
                "documentation": {"kind": "markdown", "value": summary},
                "parameters": parameters,
            }],
            "activeSignature": 0,
            "activeParameter": named.unwrap_or(call.argument),
        }))
    }

    fn completion_item(&self, name: &str, kind: Kind, origin: &Origin, order: u8) -> Json {
        let (text, doc) = self.describe(origin);
        let r#type = self.origin_type(origin);
        json!({
            "label": name,
            "kind": completion_kind(kind, &r#type),
            "detail": text.lines().next().unwrap_or_default(),
            "documentation": {"kind": "markdown", "value": doc.unwrap_or_default()},
            "sortText": format!("{order}{}{name}", u8::from(name.starts_with('_'))),
        })
    }

    pub fn completion(
        &self,
        analysis: &Analysis,
        position: Position,
        trigger: Option<&str>,
    ) -> Option<Json> {
        let offset = analysis.offset(position);
        let start = match cursor::place(&analysis.chars, offset) {
            Place::Comment => return None,
            Place::Text(start) => return self.complete_module(analysis, start, offset),
            Place::Code(_) if trigger.is_some_and(|c| c != ".") => return None,
            Place::Code(start) => start,
        };
        let mut tokens = cursor::tokens_before(analysis, start, offset);
        cursor::pop_partial_word(&mut tokens, position);

        let last = tokens.last().map(|token| &token.r#type);
        if last == Some(&TokenType::Dot) {
            tokens.pop();
            return self.complete_member(analysis, &tokens, position);
        }
        if trigger.is_some() {
            return None;
        }
        match last {
            Some(TokenType::Var | TokenType::Fn | TokenType::Class | TokenType::Property) => {
                return None;
            }
            Some(TokenType::Number)
                if tokens.last().is_some_and(|token| end_of(token) == position) =>
            {
                return None;
            }
            _ => {}
        }
        let is_catch = tokens.len() > 1
            && tokens[tokens.len() - 2].r#type == TokenType::Catch
            && last == Some(&TokenType::LeftParen);
        if is_catch {
            return None;
        }

        let mut items = Vec::new();
        let begins_argument = matches!(last, Some(TokenType::LeftParen | TokenType::Comma));
        if begins_argument && let Some(call) = cursor::enclosing_call(&tokens) {
            if call.is_declaration {
                return None;
            }
            let callee = cursor::parse(&call.callee).map(|expr| self.infer(&expr, analysis));
            let function = callee.and_then(|callee| self.callable(&callee));
            let params = function.iter().flat_map(|function| &function.params);
            for param in params.skip(call.argument) {
                items.push(json!({
                    "label": format!("{} = ", param.name),
                    "kind": 6,
                    "detail": param.default.as_ref().map(|value| format!("default: {value}")),
                    "sortText": format!("0{}", param.name),
                }));
            }
        }
        let mut names = Vec::new();
        for symbol in analysis.visible(position) {
            let (name, kind) = (
                &analysis.symbols[symbol].name,
                analysis.symbols[symbol].kind,
            );
            let origin = Origin::Site(Site {
                file: analysis.file.clone(),
                symbol,
            });
            names.push(name.clone());
            items.push(self.completion_item(name, kind, &origin, 1));
        }
        for name in self.global_names() {
            if names.contains(name) {
                continue;
            }
            if let Some(origin) = self.global(name) {
                let kind = match &origin {
                    Origin::Site(_) => Kind::Class,
                    Origin::Item(item) if matches!(item.r#type, Type::Function(_)) => {
                        Kind::Function
                    }
                    Origin::Item(_) => Kind::Variable,
                };
                items.push(self.completion_item(name, kind, &origin, 2));
            }
        }
        for keyword in KEYWORDS {
            if !names.iter().any(|name| name == keyword) {
                let order = format!("3{keyword}");
                items.push(json!({"label": keyword, "kind": 14, "sortText": order}));
            }
        }
        Some(Json::Array(items))
    }

    fn complete_member(
        &self,
        analysis: &Analysis,
        tokens: &[Token],
        position: Position,
    ) -> Option<Json> {
        let object = cursor::trailing_expression(tokens);
        let mut members = Vec::new();
        if let [token] = object
            && token.r#type == TokenType::Super
        {
            let symbol = analysis.class_at(position)?;
            let file = analysis.file.clone();
            for class in self.superclasses(&Site { file, symbol }) {
                members.extend(self.members(&Type::Instance(class)));
            }
        } else {
            let object = self.infer(&cursor::parse(object)?, analysis);
            members = self.members(&object);
        }
        let items = members
            .iter()
            .map(|member| self.completion_item(&member.name, member.kind, &member.origin, 0));
        Some(items.collect())
    }

    fn complete_module(&self, analysis: &Analysis, start: usize, offset: usize) -> Option<Json> {
        let tokens = cursor::tokens_before(analysis, 0, start - 1);
        let [.., name, paren] = tokens.as_slice() else {
            return None;
        };
        if name.lexeme != "use" || paren.r#type != TokenType::LeftParen {
            return None;
        }

        let typed: String = analysis.chars[start..offset].iter().collect();
        let mut names: Vec<(String, u8)> = Vec::new();
        if !typed.contains('/') {
            names.extend(
                self.builtins
                    .modules
                    .keys()
                    .map(|name| (name.to_string(), 9)),
            );
            let library = library_folder(&analysis.file);
            let packages = library.as_ref().map(|library| library.join("packages"));
            for folder in [packages, library].into_iter().flatten() {
                for (name, _) in modules_in(&folder, &analysis.file) {
                    names.push((format!("lib:{}", name.trim_end_matches('/')), 9));
                }
            }
        }
        if !typed.contains(':') {
            let folder = typed.rsplit_once('/').map_or("", |(folder, _)| folder);
            let prefix = if folder.is_empty() { "." } else { folder };
            let beside = Path::new(&*analysis.file).with_file_name("").join(folder);
            for (name, kind) in modules_in(&beside, &analysis.file) {
                names.push((format!("{prefix}/{name}"), kind));
            }
        }
        let libraries = libraries_of(&analysis.file);
        names.retain(|(name, _)| libraries.problem(name, &analysis.file).is_none());
        names.sort();
        names.dedup();
        let range = (analysis.position(start), analysis.position(offset));
        let range = analysis.range_to_editor(range);
        let items = names.iter().map(|(name, kind)| {
            json!({
                "label": name,
                "kind": kind,
                "filterText": name,
                "textEdit": {"range": range, "newText": name},
            })
        });
        Some(items.collect())
    }
}

struct Use {
    analysis: Rc<Analysis>,
    token: Token,
    is_name: bool,
    is_keyword: bool,
}

impl Use {
    fn range(&self) -> Json {
        self.analysis.token_to_editor(&self.token)
    }
}

fn describe_function(function: &Function) -> String {
    let word = if function.is_async { "async fn" } else { "fn" };
    format!("{word} {}", function.signature())
}

fn parameter_doc(doc: &str, name: &str) -> Option<String> {
    let start = format!("* `{name}` ");
    let mut lines = doc.lines().map(str::trim);
    lines.find_map(|line| Some(line.strip_prefix(&start)?.to_string()))
}

fn libraries_of(file: &str) -> Libraries {
    let project = Project::of_script(file).ok().flatten();
    project.map_or_else(Libraries::default, |project| project.libraries)
}

fn library_name(file: &str) -> Option<String> {
    let (_, name) = file.rsplit_once("/lib/")?;
    let name = name.strip_suffix(".kyro")?;
    let name = name.strip_suffix("/main").unwrap_or(name);
    (name.matches('/').count() < 2).then(|| format!("lib:{name}"))
}

fn modules_in(folder: &Path, except: &str) -> Vec<(String, u8)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            let main = ["main.kyro", "main.ky"].map(|main| path.join(main).is_file());
            if main.contains(&true) {
                found.push((name, 9));
            } else if !name.starts_with('.') && !matches!(name.as_str(), "target" | "packages") {
                found.push((format!("{name}/"), 19));
            }
        } else if let Some(name) = name.strip_suffix(".kyro").or(name.strip_suffix(".ky"))
            && *file_of_path(&path) != *except
        {
            found.push((name.to_string(), 17));
        }
    }
    found
}
