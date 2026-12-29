use super::types::{Function, Param, Returns, Type};
use crate::{
    interpreter::{
        interpreter::Interpreter,
        value::{Map, Value},
    },
    kyro::Kyro,
    parser::tokens::{Token, TokenType},
    stdlib,
};
use std::{
    collections::{BTreeMap, HashMap},
    rc::Rc,
};

const REFERENCE: &str = include_str!("../../docs/reference.md");
const CORE: &str = include_str!("../../docs/core.md");

macro_rules! docs {
    ($($group:literal $name:literal),* $(,)?) => {
        [$((
            concat!($group, ":", $name),
            include_str!(concat!("../../docs/", $group, "/", $name, ".md")),
        )),*]
    };
}

const MODULE_DOCS: [(&str, &str); 20] = docs![
    "std" "canvas", "std" "crypto", "std" "ffi", "std" "fs", "std" "inspect", "std" "io", "std" "json", "std" "net", "std" "os", "std" "sqlite", "std" "task",
    "std" "time", "std" "util", "lib" "datetime", "lib" "http", "lib" "json", "lib" "log", "lib" "math",
    "lib" "path", "lib" "websocket",
];

#[derive(Clone)]
pub struct Item {
    pub name: String,
    pub doc: Option<String>,
    pub r#type: Type,
}

pub struct Module {
    pub doc: Option<String>,
    pub items: Vec<Item>,
}

pub struct Builtins {
    pub globals: BTreeMap<String, Item>,
    pub modules: BTreeMap<&'static str, Module>,
    pub primitives: HashMap<&'static str, Vec<Item>>,
    pub objects: HashMap<String, Vec<Item>>,
    sections: HashMap<(&'static str, String), Section>,
}

#[derive(Default, Clone)]
struct Section {
    signature: Option<String>,
    text: String,
}

struct Row {
    signature: String,
    result: String,
    description: String,
}

impl Builtins {
    pub fn load(kyro: &mut Kyro) -> Self {
        let rows = reference_rows();
        let mut sections = HashMap::new();
        let mut objects = HashMap::new();
        for (module, text) in MODULE_DOCS {
            read_sections(module, &text.replace("\r\n", "\n"), &mut sections);
            if module.starts_with("lib:") {
                read_member_tables(module, &text.replace("\r\n", "\n"), &mut sections);
            }
            if matches!(module, "std:canvas" | "std:net" | "std:sqlite") {
                let is_async = module == "std:net";
                read_objects(&text.replace("\r\n", "\n"), is_async, &mut objects);
            }
        }
        if let [Some(image), Some(window)] = objects.get_disjoint_mut(["Image", "Window"]) {
            window.extend(image.iter().cloned());
        }
        if let Some(bind) = sections.get(&("std:ffi", "FfiLibrary.bind".to_string())) {
            let signature = bind.signature.as_deref().unwrap_or("bind()");
            let item = function_item(signature, Some(bind.text.clone()), Type::Unknown);
            objects.insert("FfiLibrary".to_string(), vec![item]);
        }

        let i = kyro.interpreter();
        let mut modules = BTreeMap::new();
        for &(name, get_module) in stdlib::NATIVE_MODULES {
            let Value::Instance(instance) = get_module() else {
                continue;
            };
            let instance = instance.borrow();
            let mut items: Vec<_> = instance
                .fields
                .iter()
                .filter(|(field, _)| *field != "__name__")
                .map(|(field, value)| {
                    let section = sections.get(&(name, field.clone()));
                    let row = rows.get(&(name.to_string(), field.clone()));
                    native_item(name, field, value, section, row)
                })
                .collect();
            items.sort_by(|a, b| a.name.cmp(&b.name));
            let doc = module_intro(name).or_else(|| instance.class.doc.clone());
            modules.insert(name, Module { doc, items });
        }

        let mut globals = BTreeMap::new();
        for (name, value) in i.globals().borrow().get_values() {
            if let Value::Class(_) = value {
                continue;
            }
            let signature = core_section(&name).and_then(|(heading, _)| heading);
            let doc = core_section(&name).map(|(_, text)| text);
            let item = match value {
                Value::Callable(callable) => {
                    let names = callable.parameter_names();
                    let result = match name.as_str() {
                        "id" => Type::Number,
                        "dir" => Type::list(Type::String),
                        "range" => Type::list(Type::Number),
                        "is_instance" => Type::Bool,
                        _ => Type::Unknown,
                    };
                    let params = with_defaults(names, signature.as_deref());
                    Item::function(&name, params, doc, result)
                }
                _ => Item {
                    name: name.clone(),
                    doc,
                    r#type: Type::String,
                },
            };
            globals.insert(name, item);
        }

        Self {
            globals,
            modules,
            primitives: primitives(i),
            objects,
            sections,
        }
    }

    pub fn library_doc(&self, module: &str, name: &str) -> Option<String> {
        let (_, section) = self
            .sections
            .iter()
            .find(|((from, key), _)| *from == module && key == name)?;
        Some(section.text.clone()).filter(|text| !text.is_empty())
    }
}

impl Item {
    fn function(name: &str, params: Vec<Param>, doc: Option<String>, result: Type) -> Self {
        let function = Function {
            name: name.to_string(),
            params,
            doc: doc.clone(),
            returns: Returns::Known(result),
            ..Function::default()
        };
        Self {
            name: name.to_string(),
            doc,
            r#type: Type::Function(Rc::new(function)),
        }
    }
}

fn native_item(
    module: &str,
    name: &str,
    value: &Value,
    section: Option<&Section>,
    row: Option<&Row>,
) -> Item {
    let doc = section
        .map(|section| section.text.clone())
        .filter(|text| !text.is_empty())
        .or_else(|| row.map(|row| row.description.clone()));
    let Value::Callable(callable) = value else {
        return Item {
            name: name.to_string(),
            doc,
            r#type: value_type(value),
        };
    };

    let documented = section.and_then(|section| section.signature.as_deref());
    let documented = documented.or(row.map(|row| row.signature.as_str()));
    let params = with_defaults(callable.parameter_names(), documented);
    let result = row.map_or(Type::Unknown, |row| type_named(&row.result));
    let is_task = module == "std:task"
        || module == "std:net"
            && matches!(
                name,
                "connect" | "http_listen" | "listen" | "udp" | "websocket" | "resolve"
            );
    let result = if is_task {
        Type::Task(Box::new(result))
    } else {
        result
    };
    Item::function(name, params, doc, result)
}

fn value_type(value: &Value) -> Type {
    match value {
        Value::String(_) => Type::String,
        Value::Number(_) => Type::Number,
        Value::Bool(_) => Type::Bool,
        Value::List(_) => Type::list(Type::Unknown),
        Value::Dict(_) => Type::Dict,
        _ => Type::Unknown,
    }
}

fn type_named(name: &str) -> Type {
    match name.trim_matches('`') {
        "String" => Type::String,
        "Number" => Type::Number,
        "Bool" => Type::Bool,
        "Nil" => Type::Nil,
        "List" => Type::list(Type::Unknown),
        "Dict" => Type::Dict,
        "Any" | "Callable" | "" => Type::Unknown,
        object => Type::Object(object.to_string()),
    }
}

fn primitives(i: &mut Interpreter) -> HashMap<&'static str, Vec<Item>> {
    let samples = [
        ("List", "### Lists", Value::list(Vec::new())),
        ("Dict", "### Dictionaries", Value::dict(Map::new())),
        ("String", "### Strings", Value::String(String::new())),
        ("Number", "### Numbers", Value::Number(0.0)),
    ];
    let core = CORE.replace("\r\n", "\n");
    let mut primitives = HashMap::new();
    for (class, heading, value) in samples {
        let documented = documented_methods(&core, heading);

        let names = stdlib::member_names(&value);
        let items = names
            .iter()
            .map(|name| {
                let token = Token::unknown().replaced(TokenType::Identifier, name);
                let found = i.attribute(value.clone(), &token);
                let names = match found {
                    Ok(Value::Callable(callable)) => callable.parameter_names(),
                    _ => Vec::new(),
                };
                let (signature, doc) = documented.get(name.as_str()).copied().unzip();
                let doc = doc.map(plain_links);
                let result = primitive_result(class, name);
                Item::function(name, with_defaults(names, signature), doc, result)
            })
            .collect();
        primitives.insert(class, items);
    }
    let documented = documented_methods(&core, "### Tasks");
    let task = |name| {
        let doc = documented.get(name).map(|(_, text)| plain_links(text));
        Item::function(name, vec![], doc, Type::Bool)
    };
    primitives.insert("Task", vec![task("cancel"), task("is_done")]);
    primitives
}

fn documented_methods<'a>(core: &'a str, heading: &str) -> HashMap<&'a str, (&'a str, &'a str)> {
    core.split_once(heading)
        .map_or("", |(_, rest)| rest.split("\n### ").next().unwrap_or(rest))
        .lines()
        .filter_map(|line| {
            let (signature, text) = line.strip_prefix("* **`.")?.split_once("`**: ")?;
            Some((signature.split('(').next()?, (signature, text)))
        })
        .collect()
}

fn primitive_result(class: &str, name: &str) -> Type {
    match (class, name) {
        (_, "len" | "index_of" | "to_number") => Type::Number,
        (_, "contains" | "has_key" | "starts_with" | "ends_with") => Type::Bool,
        (_, "join" | "to_hex" | "to_binary") => Type::String,
        ("String", "split") | ("Dict", "keys") => Type::list(Type::String),
        ("String", _) => Type::String,
        ("Number", _) => Type::Number,
        ("List", "map" | "filter" | "slice") | ("Dict", "values" | "entries") => {
            Type::list(Type::Unknown)
        }
        _ => Type::Unknown,
    }
}

fn function_item(signature: &str, doc: Option<String>, result: Type) -> Item {
    let name = signature.split('(').next().unwrap_or(signature);
    Item::function(name, parse_params(signature), doc, result)
}

fn with_defaults(names: Vec<String>, documented: Option<&str>) -> Vec<Param> {
    let documented = documented.map(parse_params).unwrap_or_default();
    if names.is_empty() {
        return documented;
    }
    names
        .into_iter()
        .map(|name| {
            let same = documented.iter().find(|param| param.name == name);
            let default = same.and_then(|param| param.default.clone());
            Param { name, default }
        })
        .collect()
}

fn parse_params(signature: &str) -> Vec<Param> {
    let Some((_, params)) = signature.split_once('(') else {
        return Vec::new();
    };
    let params = params.trim_end().trim_end_matches(')');
    let mut depth = 0;
    let mut is_string = false;
    params
        .split(|c: char| {
            match c {
                '"' => is_string = !is_string,
                '(' | '[' | '{' if !is_string => depth += 1,
                ')' | ']' | '}' if !is_string => depth -= 1,
                _ => {}
            }
            c == ',' && depth == 0 && !is_string
        })
        .filter(|param| !param.trim().is_empty())
        .map(|param| match param.split_once('=') {
            Some((name, default)) => Param {
                name: name.trim().to_string(),
                default: Some(default.trim().to_string()),
            },
            None => Param {
                name: param.trim().to_string(),
                default: None,
            },
        })
        .collect()
}

fn reference_rows() -> HashMap<(String, String), Row> {
    let mut rows = HashMap::new();
    let mut module = String::new();
    for line in REFERENCE.lines() {
        if let Some(heading) = line.strip_prefix("### `") {
            module = heading.split('`').next().unwrap_or("").to_string();
        }
        let line = line.replace("\\|", "or");
        let cells: Vec<_> = line.split('|').map(str::trim).collect();
        let (names, result, description) = match cells.as_slice() {
            [_, names, result, description, _] => (names, *result, description),
            [_, names, description, _] => (names, "", description),
            _ => continue,
        };
        for signature in names.split('`').skip(1).step_by(2) {
            let name = signature.split('(').next().unwrap_or(signature);
            let row = Row {
                signature: signature.to_string(),
                result: result.split(" or ").next().unwrap_or("").to_string(),
                description: plain_links(description),
            };
            rows.insert((module.clone(), name.to_string()), row);
        }
    }
    rows
}

fn read_sections(
    module: &'static str,
    text: &str,
    sections: &mut HashMap<(&'static str, String), Section>,
) {
    let (mut class, mut is_inside) = (String::new(), false);
    for (level, heading, body) in split_headings(text) {
        let heading = heading.trim();
        if let Some(name) = heading.strip_suffix(" (Class)") {
            class = name.to_string();
            is_inside = true;
        } else if level <= 3 {
            is_inside = level == 3
                && heading.starts_with(|c: char| c.is_ascii_uppercase())
                && heading.chars().all(|c| c.is_ascii_alphanumeric());
            if is_inside {
                class = heading.to_string();
            }
        }
        let is_member = heading.starts_with('`') || level > 3 && is_inside;
        for name in heading.trim_end_matches(" (Class)").split(" / ") {
            let signature = name.trim_matches('`').trim_start_matches('.');
            let name = signature.split('(').next().unwrap_or(signature);
            let key = if is_member && !class.is_empty() {
                format!("{class}.{name}")
            } else {
                name.to_string()
            };
            let mut section = read_section(name, body);
            if section.signature.is_none() && signature.contains('(') {
                section.signature = Some(signature.to_string());
            }
            sections.entry((module, key)).or_insert(section);
        }
    }
}

fn split_headings(text: &str) -> Vec<(usize, &str, &str)> {
    let mut starts = Vec::new();
    let mut offset = 0;
    let mut in_code = false;
    for line in text.split_inclusive('\n') {
        if line.starts_with("```") {
            in_code = !in_code;
        }
        let level = line.bytes().take_while(|&b| b == b'#').count();
        if !in_code && level > 0 {
            starts.push((offset, offset + line.len(), level, line[level..].trim()));
        }
        offset += line.len();
    }
    let ends = starts.iter().skip(1).map(|start| start.0);
    let ends: Vec<_> = ends.chain([text.len()]).collect();
    starts
        .iter()
        .zip(ends)
        .map(|(&(_, start, level, heading), end)| (level, heading, &text[start..end]))
        .collect()
}

fn read_section(name: &str, body: &str) -> Section {
    let mut text = body.trim().trim_end_matches("---").trim();
    let mut signature = None;
    if let Some(rest) = text.strip_prefix("```kyro\n")
        && let Some((code, after)) = rest.split_once("```")
    {
        let is_call = |code: &str| {
            code.strip_prefix(name)
                .is_some_and(|rest| rest.starts_with('('))
        };
        if is_call(code) && !code.trim_end().contains(")\n") {
            signature = Some(code.trim().to_string());
        } else {
            signature = code.lines().find(|line| is_call(line)).map(str::to_string);
        }
        if signature.is_some() {
            text = after.trim();
        }
    }
    Section {
        signature,
        text: plain_links(text),
    }
}

fn read_member_tables(
    module: &'static str,
    text: &str,
    sections: &mut HashMap<(&'static str, String), Section>,
) {
    for (_, heading, body) in split_headings(text) {
        let class = heading.trim_end_matches(" (Class)");
        let Some((_, table)) = body.split_once("| Member | Description |") else {
            continue;
        };
        for line in table
            .lines()
            .skip(2)
            .take_while(|line| line.starts_with('|'))
        {
            let Some((members, description)) = line.trim_matches(['|', ' ']).split_once(" | ")
            else {
                continue;
            };
            for member in members.split('`').skip(1).step_by(2) {
                let name = member.split('(').next().unwrap_or(member);
                let section = Section {
                    signature: member.contains('(').then(|| member.to_string()),
                    text: plain_links(description),
                };
                sections
                    .entry((module, format!("{class}.{name}")))
                    .or_insert(section);
            }
        }
    }
}

fn read_objects(text: &str, is_async: bool, objects: &mut HashMap<String, Vec<Item>>) {
    for (_, heading, body) in split_headings(text) {
        let Some((before, table)) = body.split_once("| Member | Description |") else {
            continue;
        };
        let name = before
            .split_once("The result is a `")
            .and_then(|(_, rest)| rest.split('`').next())
            .unwrap_or(heading);
        let mut items = Vec::new();
        for line in table
            .lines()
            .skip(2)
            .take_while(|line| line.starts_with('|'))
        {
            let Some((members, description)) = line.trim_matches(['|', ' ']).split_once(" | ")
            else {
                continue;
            };
            let doc = Some(plain_links(description));
            for member in members.split('`').skip(1).step_by(2) {
                let is_field = !member.contains('(');
                if is_field {
                    let r#type = if matches!(member, "height" | "port" | "width") {
                        Type::Number
                    } else {
                        Type::String
                    };
                    items.push(Item {
                        name: member.to_string(),
                        doc: doc.clone(),
                        r#type,
                    });
                    continue;
                }
                let result = description
                    .split('`')
                    .skip(1)
                    .step_by(2)
                    .find(|word| word.ends_with("Stream") || *word == "Image")
                    .map_or(Type::Unknown, |name| Type::Object(name.to_string()));
                let result = if is_async {
                    Type::Task(Box::new(result))
                } else {
                    result
                };
                items.push(function_item(member, doc.clone(), result));
            }
        }
        objects.insert(name.to_string(), items);
    }
}

fn module_intro(name: &str) -> Option<String> {
    let (_, text) = MODULE_DOCS.iter().find(|(module, _)| *module == name)?;
    let text = text.replace("\r\n", "\n");
    let body = text.splitn(3, "---\n").nth(2)?;
    Some(plain_links(body.split("\n\n").next()?.trim()))
}

fn core_section(name: &str) -> Option<(Option<String>, String)> {
    let core = CORE.replace("\r\n", "\n");
    split_headings(&core)
        .into_iter()
        .find_map(|(_, heading, body)| {
            let heading = heading.strip_prefix('`')?.strip_suffix('`')?;
            if heading.split('(').next() != Some(name) {
                return None;
            }
            let lines: Vec<_> = body
                .trim()
                .trim_end_matches("---")
                .lines()
                .filter(|line| !line.starts_with("* **Backend Implementation"))
                .collect();
            Some((
                Some(heading.to_string()),
                plain_links(lines.join("\n").trim()),
            ))
        })
}

// links between pages of the documentation don't work in an editor
fn plain_links(text: &str) -> String {
    let mut result = String::new();
    let mut rest = text;
    while let Some(middle) = rest.find("](") {
        let start = rest[..middle].rfind('[');
        let end = rest[middle..].find(')').map(|end| middle + end);
        let (Some(start), Some(end)) = (start, end) else {
            break;
        };
        if rest[middle + 2..].starts_with("http") {
            result.push_str(&rest[..=end]);
        } else {
            result.push_str(&rest[..start]);
            result.push_str(&rest[start + 1..middle]);
        }
        rest = &rest[end + 1..];
    }
    result + rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        kyro::BOOTSTRAP_SRC,
        lsp::{
            analysis::{Analysis, Kind},
            types::Site,
            workspace::{Origin, Workspace, file_of_path},
        },
    };
    use std::path::{Path, PathBuf};

    fn library() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("lib")
    }

    fn squeeze(text: &str) -> String {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        text.replace("( ", "(").replace(" )", ")")
    }

    fn names(params: &[Param]) -> Vec<&str> {
        params.iter().map(|param| param.name.as_str()).collect()
    }

    fn assert_none(problems: Vec<String>) {
        let count = problems.len();
        assert!(problems.is_empty(), "{count}:\n{}", problems.join("\n"));
    }

    fn compare(
        name: &str,
        section: Option<&Section>,
        signature: Option<String>,
        doc: Option<&str>,
        problems: &mut Vec<String>,
    ) {
        let Some(section) = section else {
            problems.push(format!("{name}: missing in the docs"));
            return;
        };
        if let Some(signature) = signature {
            let documented = section.signature.as_deref().map(squeeze);
            if documented.as_deref() != Some(&squeeze(&signature)) {
                problems.push(format!(
                    "{name}: `{signature}` is documented as {documented:?}"
                ));
            }
        }
        let Some(doc) = doc else {
            problems.push(format!("{name}: missing docstring"));
            return;
        };
        let text = squeeze(&section.text);
        for line in doc.lines().filter(|line| !line.trim().is_empty()) {
            if !text.contains(&squeeze(line)) {
                problems.push(format!("{name}: not in the docs: {line}"));
            }
        }
    }

    #[test]
    fn library_docs_match_the_code() {
        let mut kyro = Kyro::new();
        let workspace = Workspace::new(&mut kyro);
        let builtins = &workspace.builtins;
        let rows = reference_rows();
        let mut problems = Vec::new();

        for (module, _) in MODULE_DOCS {
            let Some(name) = module.strip_prefix("lib:") else {
                continue;
            };
            let files = [format!("{name}.kyro"), format!("{name}/main.kyro")];
            let mut files = files.iter().map(|file| library().join(file));
            let file = file_of_path(&files.find(|file| file.is_file()).unwrap());
            let doc = workspace.analysis(&file).unwrap().doc.clone();
            if doc.map(|doc| squeeze(&doc)) != module_intro(module).map(|doc| squeeze(&doc)) {
                problems.push(format!("{module}: the introduction differs"));
            }

            let section = |key: &str| builtins.sections.get(&(module, key.to_string()));
            for member in workspace.members(&Type::File(file)) {
                let name = member.name.as_str();
                let known = workspace.origin_type(&member.origin);
                if name.starts_with('_') || matches!(known, Type::File(_) | Type::Native(_)) {
                    continue;
                }
                let label = format!("{module} {name}");
                match rows.get(&(module.to_string(), name.to_string())) {
                    None => problems.push(format!("{label}: missing in reference.md")),
                    Some(row) if row.signature.contains('(') => {
                        let documented = parse_params(&row.signature);
                        let callable = workspace.callable(&known).unwrap();
                        let actual = names(&callable.params);
                        if !actual.starts_with(&names(&documented)) {
                            problems.push(format!(
                                "{label}: {:?} in reference.md, not {actual:?}",
                                row.signature
                            ));
                        }
                    }
                    Some(_) => {}
                }
                match &known {
                    Type::Function(function) => {
                        let mut function = function.as_ref().clone();
                        function.name = name.to_string();
                        let (signature, doc) = (function.signature(), function.doc.as_deref());
                        compare(&label, section(name), Some(signature), doc, &mut problems);
                    }
                    Type::Class(class) => {
                        let signature = workspace.callable(&known).map(|init| init.signature());
                        let analysis = workspace.analysis(&class.file).unwrap();
                        let doc = analysis.symbols[class.symbol].doc.as_deref();
                        compare(&label, section(name), signature, doc, &mut problems);
                        for member in workspace.members(&known) {
                            let Origin::Site(Site { file, symbol }) = &member.origin else {
                                continue;
                            };
                            let is_checked = matches!(member.kind, Kind::Method | Kind::Property);
                            if member.name.starts_with('_') || !is_checked {
                                continue;
                            }
                            let analysis = workspace.analysis(file).unwrap();
                            let symbol = &analysis.symbols[*symbol];
                            let function = symbol.function.as_ref();
                            let signature = function.filter(|function| !function.is_property);
                            let owner = symbol.owner.map(|owner| &analysis.symbols[owner].name);
                            let documented = section(&format!("{name}.{}", member.name))
                                .or_else(|| section(&format!("{}.{}", owner?, member.name)))
                                .or_else(|| section(&member.name));
                            compare(
                                &format!("{label}.{}", member.name),
                                documented,
                                signature.map(|function| function.signature()),
                                symbol.doc.as_deref(),
                                &mut problems,
                            );
                        }
                    }
                    _ if section(name).is_none() => {
                        problems.push(format!("{label}: missing in the docs"));
                    }
                    _ => {}
                }
            }
        }
        assert_none(problems);
    }

    #[test]
    fn library_code_is_documented() {
        let mut problems = Vec::new();
        let mut folders = vec![library()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                if path.extension().is_none_or(|extension| extension != "kyro") {
                    continue;
                }
                let file = file_of_path(&path);
                let analysis = Analysis::new(file.clone(), &std::fs::read_to_string(path).unwrap());
                if analysis.doc.is_none() {
                    problems.push(format!("{file}: missing docstring"));
                }
                for symbol in &analysis.symbols {
                    let is_function = matches!(
                        symbol.kind,
                        Kind::Class | Kind::Function | Kind::Method | Kind::Property
                    );
                    let is_reachable = symbol.is_global || symbol.owner.is_some();
                    let is_special = symbol.name.starts_with("__");
                    if is_function && is_reachable && !is_special && symbol.doc.is_none() {
                        let line = symbol.token.position.line;
                        problems.push(format!("{file}:{line} {}", symbol.name));
                    }
                }
            }
        }
        assert_none(problems);
    }

    #[test]
    fn native_docs_match_the_code() {
        let mut kyro = Kyro::new();
        let builtins = Builtins::load(&mut kyro);
        let i = kyro.interpreter();
        let rows = reference_rows();
        let mut problems = Vec::new();

        for &(module, get_module) in stdlib::NATIVE_MODULES {
            let Value::Instance(instance) = get_module() else {
                continue;
            };
            let instance = instance.borrow();
            let intro = module_intro(module).unwrap_or_default();
            if !intro.starts_with(instance.class.doc.as_deref().unwrap_or("?")) {
                problems.push(format!("{module}: the introduction differs"));
            }
            for (name, value) in &instance.fields {
                let Value::Callable(callable) = value else {
                    continue;
                };
                let label = format!("{module} {name}");
                let mut actual = Vec::new();
                for name in callable.parameter_names() {
                    let default = callable.default_value(i, &name).map(|_| String::new());
                    actual.push(Param { name, default });
                }
                match builtins.sections.get(&(module, name.clone())) {
                    Some(section) if !section.text.is_empty() => {
                        let documented = section.signature.as_deref().map(parse_params);
                        let documented = documented.unwrap_or_default();
                        let has_default = |params: &[Param]| {
                            let defaults = params.iter().map(|param| param.default.is_some());
                            defaults.collect::<Vec<_>>()
                        };
                        if names(&documented) != names(&actual)
                            || has_default(&documented) != has_default(&actual)
                        {
                            problems.push(format!("{label}: {actual:?} but {documented:?}"));
                        }
                    }
                    _ => problems.push(format!("{label}: missing in the docs")),
                }
                match rows.get(&(module.to_string(), name.clone())) {
                    Some(row) if names(&parse_params(&row.signature)) == names(&actual) => {}
                    Some(row) => problems.push(format!(
                        "{label}: {:?} in reference.md, not {:?}",
                        row.signature,
                        names(&actual)
                    )),
                    None => problems.push(format!("{label}: missing in reference.md")),
                }
            }
        }
        assert_none(problems);
    }

    #[test]
    fn core_docs_match_the_code() {
        let mut kyro = Kyro::new();
        let builtins = Builtins::load(&mut kyro);
        let core = CORE.replace("\r\n", "\n");
        let mut problems = Vec::new();

        let headings = [
            ("List", "### Lists"),
            ("Dict", "### Dictionaries"),
            ("String", "### Strings"),
            ("Number", "### Numbers"),
            ("Task", "### Tasks"),
        ];
        for (class, heading) in headings {
            let documented = documented_methods(&core, heading);
            for item in &builtins.primitives[class] {
                let Type::Function(function) = &item.r#type else {
                    continue;
                };
                let signature = documented.get(item.name.as_str()).map(|found| found.0);
                let params = signature.map(parse_params);
                if params.as_deref().map(names) != Some(names(&function.params)) {
                    let actual = function.signature();
                    problems.push(format!("{class}.{actual}: documented as {signature:?}"));
                }
            }
            for name in documented.keys() {
                if !builtins.primitives[class].iter().any(|i| i.name == *name) {
                    problems.push(format!("{class}.{name}: doesn't exist"));
                }
            }
        }

        for (name, item) in &builtins.globals {
            if item.doc.is_none() {
                problems.push(format!("{name}: missing in core.md"));
            }
            let Type::Function(function) = &item.r#type else {
                continue;
            };
            let signature = core_section(name).and_then(|(heading, _)| heading);
            let params = signature.as_deref().map(parse_params).unwrap_or_default();
            if names(&params) != names(&function.params) {
                problems.push(format!(
                    "{}: documented as {signature:?}",
                    function.signature()
                ));
            }
        }

        let text = squeeze(&plain_links(&core));
        let bootstrap = Analysis::new(Rc::from("bootstrap.kyro"), BOOTSTRAP_SRC);
        for symbol in bootstrap.symbols.iter().filter(|s| s.kind == Kind::Class) {
            match &symbol.doc {
                Some(doc) if text.contains(&squeeze(doc)) => {}
                doc => problems.push(format!("{}: {doc:?} isn't in core.md", symbol.name)),
            }
        }
        assert_none(problems);
    }
}
