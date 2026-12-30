use crate::{help::VERSION, launch, stdlib};
use std::path::{Path, PathBuf};
use toml::{Table, Value};

pub const FILE_NAME: &str = "kyro.toml";
pub const LIBRARY: &str = ".kyro/lib";
pub const PROGRAM: &str = if cfg!(windows) {
    ".kyro/kyro.exe"
} else {
    ".kyro/kyro"
};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Default)]
pub struct Libraries {
    pub enabled: Option<Vec<String>>,
    pub disabled: Vec<String>,
}

impl Libraries {
    pub fn problem(&self, module: &str, importer: &str) -> Option<String> {
        if self.enabled.is_none() && self.disabled.is_empty() {
            return None;
        }
        let name = match stdlib::find_native_module(module) {
            Some((name, _)) => name,
            None if module.starts_with("lib:") => module,
            None => return None,
        };
        let is_in = |entries: &Vec<String>| {
            entries.iter().any(|entry| {
                name.strip_prefix(entry.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
            })
        };
        if is_in(&self.disabled) {
            return Some(format!("Module '{name}' is disabled in {FILE_NAME}."));
        }
        let enabled = self.enabled.as_ref()?;
        (!is_in(enabled) && !stdlib::is_library_file(importer))
            .then(|| format!("Module '{name}' is not enabled in {FILE_NAME}."))
    }
}

pub struct Project {
    folder: PathBuf,
    kyro: Option<String>,
    pub name: String,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub version: Option<String>,
    #[cfg_attr(not(windows), allow(dead_code))]
    pub description: Option<String>,
    main: String,
    output: Option<String>,
    pub libraries: Libraries,
}

fn folder_of(script: &str) -> PathBuf {
    Path::new(".").join(script).with_file_name("")
}

fn folder_around(folder: &Path) -> Option<PathBuf> {
    let folder = std::path::absolute(folder).ok()?;
    let mut folders = folder.ancestors();
    let found = folders.find(|folder| folder.join(FILE_NAME).is_file())?;
    Some(found.to_path_buf())
}

pub fn library_folder(importer: &str) -> Option<PathBuf> {
    folder_around(&folder_of(importer)).map(|folder| folder.join(LIBRARY))
}

pub fn library_hint(module: &str, importer: &str) -> &'static str {
    if !module.starts_with("lib:") {
        return "";
    }
    match library_folder(importer) {
        None => {
            " Libraries are loaded from the '.kyro/lib' of a project, which 'kyro init' creates."
        }
        Some(library) if !library.is_dir() => {
            " This project has no '.kyro/lib', which 'kyro sync' creates."
        }
        Some(_) => "",
    }
}

pub fn copy_folder(source: &Path, target: &Path) -> std::io::Result<()> {
    let entries: Vec<_> = std::fs::read_dir(source)?.collect::<std::io::Result<_>>()?;
    std::fs::create_dir_all(target)?;
    for entry in entries {
        let target = target.join(entry.file_name());
        if entry.path().is_dir() {
            copy_folder(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

impl Project {
    pub fn find(folder: &Path) -> Result<Option<Self>> {
        let Some(folder) = folder_around(folder) else {
            return Ok(None);
        };
        let path = folder.join(FILE_NAME);
        let shown = shorten(&path);
        let text = std::fs::read_to_string(&path)
            .map_err(|error| format!("could not read '{}': {error}", shown.display()))?;
        Self::parse(&folder, &text)
            .map(Some)
            .map_err(|error| format!("'{}' is invalid: {}", shown.display(), error.trim_end()))
    }

    pub fn of_script(script: &str) -> Result<Option<Self>> {
        Self::find(&folder_of(script))
    }

    pub fn here() -> Result<Option<Self>> {
        Self::find(Path::new("."))
    }

    fn parse(folder: &Path, text: &str) -> Result<Self> {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut file: Table = text
            .parse()
            .map_err(|error: toml::de::Error| error.to_string())?;
        let mut project = Section::take(&mut file, "project")?;
        let mut build = Section::take(&mut file, "build")?;
        let mut libraries = Section::take(&mut file, "libraries")?;
        if let Some(name) = file.keys().next() {
            return Err(format!(
                "unknown section '{name}', expected 'project', 'build' or 'libraries'."
            ));
        }

        let name = project
            .text("name")?
            .ok_or("'name' is missing in [project].")?;
        if name.contains(['/', '\\']) {
            return Err("'name' in [project] can't contain slashes.".to_string());
        }
        let result = Self {
            folder: folder.to_path_buf(),
            kyro: project.text("kyro")?,
            name,
            version: project.text("version")?,
            description: project.text("description")?,
            main: project.text("main")?.unwrap_or("main.kyro".to_string()),
            output: build.text("output")?,
            libraries: Libraries {
                enabled: libraries.modules("enabled")?,
                disabled: libraries.modules("disabled")?.unwrap_or_default(),
            },
        };
        for section in [project, build, libraries] {
            section.finish()?;
        }
        Ok(result)
    }

    pub fn check_version(&self) -> Result<()> {
        match &self.kyro {
            Some(pinned) if pinned.trim_start_matches('v') != VERSION.trim() => Err(format!(
                "{FILE_NAME} needs kyro {pinned}, but this is kyro {}.",
                VERSION.trim()
            )),
            _ => Ok(()),
        }
    }

    pub fn has_program(&self) -> bool {
        self.folder.join(PROGRAM).is_file()
    }

    pub fn is_running(&self) -> bool {
        let program = std::fs::canonicalize(self.folder.join(PROGRAM));
        let current = std::env::current_exe().and_then(std::fs::canonicalize);
        program.is_ok_and(|program| current.is_ok_and(|current| current == program))
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn enter(&self) -> Result<()> {
        if !self.has_program() {
            return Err(format!(
                "this project has no '{PROGRAM}'. run 'kyro sync' in '{}' to create it.",
                self.folder.display()
            ));
        }
        let program = self.folder.join(PROGRAM);
        if !self.is_running() {
            return launch::run_instead(&program)
                .map_err(|error| format!("could not run '{}': {error}", program.display()));
        }
        self.check_version()
            .map_err(|error| format!("{error} install that version and run 'kyro sync'."))
    }

    pub fn script(&self) -> Result<String> {
        let path = shorten(&self.folder.join(&self.main));
        if !path.is_file() {
            return Err(format!(
                "the main script '{}' of {FILE_NAME} doesn't exist.",
                path.display()
            ));
        }
        Ok(path.to_string_lossy().into_owned())
    }

    pub fn is_main(&self, script: &str) -> bool {
        let main = std::fs::canonicalize(self.folder.join(&self.main));
        main.is_ok_and(|main| std::fs::canonicalize(script).is_ok_and(|script| script == main))
    }

    pub fn output(&self) -> String {
        let output = self.output.as_ref().unwrap_or(&self.name);
        shorten(&self.folder.join(output))
            .to_string_lossy()
            .into_owned()
    }
}

fn shorten(path: &Path) -> PathBuf {
    let current = std::env::current_dir().unwrap_or_default();
    path.strip_prefix(current).unwrap_or(path).to_path_buf()
}

struct Section {
    name: &'static str,
    values: Table,
}

impl Section {
    fn take(file: &mut Table, name: &'static str) -> Result<Self> {
        match file.remove(name) {
            None => Ok(Self {
                name,
                values: Table::new(),
            }),
            Some(Value::Table(values)) => Ok(Self { name, values }),
            Some(_) => Err(format!("'{name}' must be a section, such as [{name}].")),
        }
    }

    fn text(&mut self, key: &str) -> Result<Option<String>> {
        match self.values.remove(key) {
            None => Ok(None),
            Some(Value::String(text)) if !text.trim().is_empty() => Ok(Some(text)),
            Some(_) => Err(format!(
                "'{key}' in [{}] must be a string that isn't empty.",
                self.name
            )),
        }
    }

    fn modules(&mut self, key: &str) -> Result<Option<Vec<String>>> {
        let Some(value) = self.values.remove(key) else {
            return Ok(None);
        };
        let names: Option<Vec<String>> = value.as_array().and_then(|values| {
            let names = values.iter().map(|value| value.as_str().map(String::from));
            names.collect()
        });
        let names = names.ok_or_else(|| {
            format!(
                "'{key}' in [{}] must be a list of strings, such as [\"std:ffi\"].",
                self.name
            )
        })?;
        for name in &names {
            let is_known = name == "std:canvas"
                || name.starts_with("lib:")
                || name.starts_with("std:") && stdlib::find_native_module(name).is_some();
            if !is_known {
                return Err(format!(
                    "'{name}' in [{}] is not a library. Use names such as 'std:ffi' or 'lib:http'.",
                    self.name
                ));
            }
        }
        Ok(Some(names))
    }

    fn finish(self) -> Result<()> {
        match self.values.keys().next() {
            Some(key) => Err(format!("unknown setting '{key}' in [{}].", self.name)),
            None => Ok(()),
        }
    }
}

pub fn template(name: &str) -> String {
    let name = serde_json::Value::from(name);
    format!(
        r#"[project]
name = {name}
kyro = "{}"
version = "0.1.0"
description = "A Kyro project"
main = "main.kyro"

[build]
output = {name}

[libraries]
disabled = []
"#,
        VERSION.trim()
    )
}
