use crate::{
    diagnostics::{fail, report},
    interpreter::{
        chunk::{DefaultValue, Op, Proto},
        value::Value,
    },
    kyro::Kyro,
    parser::tokens::Token,
    project::{FILE_NAME, Libraries, Project, library_folder, library_hint},
    stdlib,
};
use std::{
    collections::BTreeMap,
    fs::File,
    io::{Error, ErrorKind, Read, Result, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
};

const MARKER: &[u8; 8] = b"KYROEXE1";
const FOOTER_SIZE: u64 = 16;

type Imports = BTreeMap<String, String>;
type Modules = BTreeMap<String, (String, Imports)>;

#[derive(Default)]
pub struct Bundle {
    main: String,
    modules: Modules,
    pub libraries: Libraries,
}

impl Bundle {
    pub fn of_this_program() -> Result<Option<Self>> {
        let mut file = File::open(std::env::current_exe()?)?;
        let size = file.metadata()?.len();
        let Some(footer_start) = size.checked_sub(FOOTER_SIZE) else {
            return Ok(None);
        };

        let mut length = [0; 8];
        let mut marker = [0; 8];
        file.seek(SeekFrom::Start(footer_start))?;
        file.read_exact(&mut length)?;
        file.read_exact(&mut marker)?;
        if marker != *MARKER {
            return Ok(None);
        }

        let length = u64::from_le_bytes(length);
        let start = footer_start
            .checked_sub(length)
            .ok_or_else(|| Error::new(ErrorKind::InvalidData, "this executable is damaged"))?;
        file.seek(SeekFrom::Start(start))?;
        let mut content = Vec::new();
        file.take(length).read_to_end(&mut content)?;
        let (main, modules, enabled, disabled) = serde_json::from_slice(&content)?;
        Ok(Some(Self {
            main,
            modules,
            libraries: Libraries { enabled, disabled },
        }))
    }

    pub fn is_empty(&self) -> bool {
        self.modules.is_empty()
    }

    pub fn main(&self) -> (String, String) {
        (self.main.clone(), self.text(&self.main))
    }

    pub fn text(&self, module: &str) -> String {
        let module = self.modules.get(module);
        module.map_or(String::new(), |(text, _)| text.clone())
    }

    pub fn find(&self, name: &str, importer: &str) -> Option<String> {
        let own = self.modules.get(importer);
        if let Some(found) = own.and_then(|(_, imports)| imports.get(name)) {
            return Some(found.clone());
        }
        if !name.starts_with("lib:") {
            return None;
        }
        let mut modules = self.modules.values();
        modules.find_map(|(_, imports)| imports.get(name)).cloned()
    }

    fn write_to(&self, file: &mut File) -> Result<()> {
        let content = serde_json::to_vec(&(
            &self.main,
            &self.modules,
            &self.libraries.enabled,
            &self.libraries.disabled,
        ))?;
        file.seek(SeekFrom::End(0))?;
        file.write_all(&content)?;
        file.write_all(&(content.len() as u64).to_le_bytes())?;
        file.write_all(MARKER)
    }
}

struct Collector {
    folder: PathBuf,
    library: Option<PathBuf>,
    modules: Modules,
    libraries: Libraries,
    failed: bool,
}

impl Collector {
    fn add(&mut self, path: &str) -> Result<String> {
        let full_path = std::fs::canonicalize(path)?;
        let name = self.name_of(&full_path);
        if self.modules.contains_key(&name) {
            return Ok(name);
        }

        let text = std::fs::read_to_string(path)?;
        let script = Kyro::compile(path, &text);
        self.modules.insert(name.clone(), (text, Imports::new()));
        let Some(script) = script else {
            self.failed = true;
            return Ok(name);
        };

        let mut found = Vec::new();
        find_imports(&script, &mut found);
        for (token, module) in found {
            let Some(module) = module else {
                eprintln!(
                    "\x1b[1;33mwarning\x1b[0m: the module of this 'use' is only known when it runs, so it can't be included:"
                );
                eprintln!("  --> {}", token.location());
                continue;
            };
            if let Some(message) = self.libraries.problem(&module, path) {
                report(&message, &token);
                self.failed = true;
                continue;
            }
            if stdlib::find_native_module(&module).is_some() {
                continue;
            }
            let Some(file) = stdlib::resolve_module_path(&module, path) else {
                let hint = library_hint(&module, path);
                report(&format!("Module '{module}' not found.{hint}"), &token);
                self.failed = true;
                continue;
            };
            match self.add(&file) {
                Ok(target) => {
                    if let Some((_, imports)) = self.modules.get_mut(&name) {
                        imports.insert(module, target);
                    }
                }
                Err(error) => {
                    report(&format!("Could not read '{file}': {error}"), &token);
                    self.failed = true;
                }
            }
        }
        Ok(name)
    }

    fn name_of(&self, path: &Path) -> String {
        let inside = |folder: &PathBuf| path.strip_prefix(folder).ok();
        let name = match self.library.as_ref().and_then(inside) {
            Some(rest) => format!("lib:{}", rest.display()),
            None => relative_to(path, &self.folder).display().to_string(),
        };
        if cfg!(windows) {
            name.replace('\\', "/")
        } else {
            name
        }
    }
}

fn relative_to(path: &Path, folder: &Path) -> PathBuf {
    let pairs = path.components().zip(folder.components());
    let shared = pairs.take_while(|(a, b)| a == b).count();
    if shared == 0 {
        return path.to_path_buf();
    }
    let up = folder.components().skip(shared).map(|_| "..");
    let mut relative: PathBuf = up.collect();
    relative.extend(path.components().skip(shared));
    relative
}

fn find_imports(proto: &Proto, found: &mut Vec<(Token, Option<String>)>) {
    for (index, op) in proto.code.iter().enumerate() {
        let Op::GetGlobal { token } = op else {
            continue;
        };
        let token = &proto.tokens[*token as usize];
        if token.lexeme != "use" {
            continue;
        }
        let module = match (proto.code.get(index + 1), proto.code.get(index + 2)) {
            (Some(Op::Const(constant)), Some(Op::Call(1) | Op::CallKeyword(_))) => {
                match &proto.constants[*constant as usize] {
                    Value::String(name) => Some(name.clone()),
                    _ => None,
                }
            }
            _ => None,
        };
        found.push((token.clone(), module));
    }

    for inner in &proto.protos {
        find_imports(inner, found);
    }
    for param in &proto.params {
        if let Some(DefaultValue::Computed(value)) = &param.default {
            find_imports(value, found);
        }
    }
}

fn collect(script: &str, libraries: Libraries) -> Result<Option<Bundle>> {
    let full_path = std::fs::canonicalize(script)?;
    let mut collector = Collector {
        folder: full_path.with_file_name(""),
        library: library_folder(script).and_then(|folder| std::fs::canonicalize(folder).ok()),
        modules: Modules::new(),
        libraries,
        failed: false,
    };
    let main = collector.add(script)?;
    Ok((!collector.failed).then_some(Bundle {
        main,
        modules: collector.modules,
        libraries: collector.libraries,
    }))
}

fn output_path(script: &str, output: Option<&str>) -> PathBuf {
    let name = match output {
        Some(output) => output.into(),
        None => Path::new(script).file_stem().unwrap_or_default().to_owned(),
    };
    let has_suffix = name
        .to_string_lossy()
        .to_lowercase()
        .ends_with(std::env::consts::EXE_SUFFIX);
    let mut path = name;
    if !has_suffix {
        path.push(std::env::consts::EXE_SUFFIX);
    }
    path.into()
}

fn write_executable(bundle: &Bundle, output: &Path, project: Option<&Project>) -> Result<()> {
    let mut temporary = output.as_os_str().to_owned();
    temporary.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(temporary);

    let write = || {
        if let Some(folder) = output.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::copy(std::env::current_exe()?, &temporary)?;
        #[cfg(windows)]
        if let Some(project) = project {
            let file_name = output.file_name().unwrap_or_default().to_string_lossy();
            crate::version_info::write(project, &temporary, &file_name)?;
        }
        #[cfg(not(windows))]
        let _ = project;
        let mut file = File::options().write(true).open(&temporary)?;
        bundle.write_to(&mut file)?;
        drop(file);
        std::fs::rename(&temporary, output)
    };
    let result = write();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn build(arguments: &[&str]) {
    let (script, output) = match arguments {
        [] => (None, None),
        ["-o", output] => (None, Some(*output)),
        [script] if *script != "-o" => (Some(script.to_string()), None),
        [script, "-o", output] | ["-o", output, script] => {
            (Some(script.to_string()), Some(*output))
        }
        _ => fail("usage: kyro build [file.kyro] [-o <output>]"),
    };
    let project = match &script {
        Some(script) => Project::of_script(script),
        None => Project::here(),
    };
    let project = project.unwrap_or_else(|message| fail(&message));
    if let Some(Err(message)) = project.as_ref().map(Project::enter) {
        fail(&message);
    }
    let script = match (script, &project) {
        (Some(script), _) => script,
        (None, Some(project)) => project.script().unwrap_or_else(|message| fail(&message)),
        (None, None) => fail(&format!(
            "there is no {FILE_NAME} in this folder or above it. usage: kyro build [file.kyro] [-o <output>]"
        )),
    };
    let script = script.as_str();
    let libraries = project.as_ref().map(|project| project.libraries.clone());
    let project = project.filter(|project| project.is_main(script));

    let bundle = match collect(script, libraries.unwrap_or_default()) {
        Ok(Some(bundle)) => bundle,
        Ok(None) => std::process::exit(70),
        Err(error) => fail(&format!("could not read '{script}': {error}")),
    };

    let project_output = project.as_ref().map(Project::output);
    let output = output_path(script, output.or(project_output.as_deref()));
    let shown = output.display();
    let is_output = |path: &Path| {
        std::fs::canonicalize(path)
            .is_ok_and(|path| std::fs::canonicalize(&output).is_ok_and(|output| output == path))
    };
    if is_output(Path::new(script)) || std::env::current_exe().is_ok_and(|path| is_output(&path)) {
        fail(&format!(
            "'{shown}' would be overwritten, choose another name with -o."
        ));
    }
    if let Err(error) = write_executable(&bundle, &output, project.as_ref()) {
        fail(&format!("could not write '{shown}': {error}"));
    }
    println!("\x1b[1;32msuccess\x1b[0m: built '{shown}'.");
}
