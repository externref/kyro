use crate::{
    diagnostics::fail,
    kyro::Kyro,
    project::{self, Project},
};
use std::{
    io::ErrorKind,
    path::{Path, PathBuf},
};

pub const FORMATTER_SRC: &str = include_str!("formatter.kyro");
pub const VERSION: &str = include_str!(".version");

pub fn print_help() {
    println!(
        "\x1b[1;33mkyro [{}]\x1b[0m - an open source language based on lox interpreter",
        VERSION
    );
    println!();
    println!("\x1b[1;33mlinks:\x1b[0m");
    println!("  github  \x1b[4;36mhttps://github.com/externref/kyro\x1b[0m");
    println!("  docs    \x1b[4;36mhttps://kyro.externref.dev\x1b[0m");
    println!();
    println!("\x1b[1;33musage:\x1b[0m");
    println!("  kyro                     \x1b[90mstart the interactive repl\x1b[0m");
    println!("  kyro \x1b[1m<file.kyro>\x1b[0m         \x1b[90mrun a script file\x1b[0m");
    println!(
        "  kyro \x1b[1minit\x1b[0m                \x1b[90minitialize a new project setup\x1b[0m"
    );
    println!("  kyro \x1b[1mfmt\x1b[0m                 \x1b[90mformat code\x1b[0m");
    println!(
        "  kyro \x1b[1msync\x1b[0m                \x1b[90mset up the '.kyro' folder of a project again\x1b[0m"
    );
    println!(
        "  kyro \x1b[1mrun\x1b[0m                 \x1b[90mrun the project in this folder\x1b[0m"
    );
    println!(
        "  kyro \x1b[1mbuild [file.kyro]\x1b[0m   \x1b[90mbuild an executable from a script or project\x1b[0m"
    );
    println!("  kyro \x1b[1mlsp\x1b[0m                 \x1b[90mstart the language server\x1b[0m");
    println!(
        "  kyro \x1b[1mhelp\x1b[0m | \x1b[1m--help\x1b[0m | \x1b[1m-h\x1b[0m  \x1b[90mshow this help menu\x1b[0m"
    );
    println!(
        "  kyro \x1b[1m--version\x1b[0m | \x1b[1m-v\x1b[0m      \x1b[90mshow kyro version\x1b[0m"
    );
    println!();
    println!("\x1b[1;33mcommands:\x1b[0m");
    println!(
        "  \x1b[1minit\x1b[0m    creates 'kyro.toml', a default 'main.kyro', and a copy of kyro and its libraries in '.kyro'"
    );
    println!(
        "  \x1b[1msync\x1b[0m    replaces '.kyro' with a new copy, such as after cloning or copying a project"
    );
    println!("  \x1b[1mrun\x1b[0m     runs the main script of the project's 'kyro.toml'.");
    println!("  \x1b[1mfmt\x1b[0m     formats the current directory's kyro source files.");
    println!(
        "  \x1b[1mbuild\x1b[0m   puts a script and its modules into one executable. '-o <output>' sets its name."
    );
    println!(
        "  \x1b[1mlsp\x1b[0m     runs the language server, which editors start by themselves."
    );
}

pub fn init_project() -> std::io::Result<()> {
    let default_main = r#"var io = use("std:io");

fn main() {
    io.println("hello, world!");
}

main();
"#;
    let folder = std::env::current_dir()?;
    check_folder(&folder);
    let name = folder.file_name().map(|name| name.to_string_lossy());
    let config = project::template(name.as_deref().unwrap_or("app"));
    for (file, text) in [
        (project::FILE_NAME, config.as_str()),
        ("main.kyro", default_main),
    ] {
        if Path::new(file).exists() {
            print_kept(file);
        } else {
            std::fs::write(file, text)?;
            println!("\x1b[1;32msuccess\x1b[0m: created '{file}'.");
        }
    }
    ignore_folder(&folder)?;
    if Path::new(".kyro").exists() {
        print_kept(".kyro");
        println!("run 'kyro sync' to replace it with a new copy.");
        return Ok(());
    }
    sync_project()
}

pub fn sync_project() -> std::io::Result<()> {
    let project = match Project::here() {
        Ok(Some(project)) => project,
        Ok(None) => fail(&format!(
            "there is no {} in this folder or above it. create one with 'kyro init'.",
            project::FILE_NAME
        )),
        Err(message) => fail(&message),
    };
    check_folder(project.folder());
    if project.is_running() {
        fail(
            "the kyro of a project can't replace itself. run 'kyro sync' with the installed kyro.",
        );
    }
    if let Err(message) = project.check_version() {
        fail(&format!(
            "{message} install that version, such as with the '--version' option of the install script, and run 'kyro sync'."
        ));
    }
    let Some(library) = installed_library() else {
        fail(
            "could not find the libraries to copy. set KYRO_HOME to the folder where kyro is installed.",
        );
    };

    ignore_folder(project.folder())?;
    if let Err(error) = replace_copy(project.folder(), &library) {
        fail(&format!("could not create '.kyro': {error}"));
    }
    println!(
        "\x1b[1;32msuccess\x1b[0m: copied kyro {} and its libraries to '.kyro'.",
        VERSION.trim()
    );
    Ok(())
}

fn replace_copy(folder: &Path, library: &Path) -> std::io::Result<()> {
    let target = folder.join(".kyro");
    std::fs::create_dir_all(&target)?;
    for entry in std::fs::read_dir(&target)?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("old-") {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }

    let id = std::process::id();
    let new = target.join(format!("new-{id}"));
    let old = target.join(format!("old-{id}"));
    let program = folder.join(project::PROGRAM);
    let new_program = new.join(program.file_name().unwrap_or_default());
    let copy = || {
        std::fs::create_dir_all(&new)?;
        std::fs::create_dir_all(&old)?;
        std::fs::copy(std::env::current_exe()?, &new_program)?;
        project::copy_folder(library, &new.join("lib"))?;
        swap(&new_program, &program, &old.join("kyro"))?;
        swap(
            &new.join("lib"),
            &folder.join(project::LIBRARY),
            &old.join("lib"),
        )
    };
    let result = copy();
    let _ = std::fs::remove_dir_all(&new);
    let _ = std::fs::remove_dir_all(&old);
    result
}

fn swap(new: &Path, target: &Path, old: &Path) -> std::io::Result<()> {
    let had_target = target.exists();
    if had_target {
        std::fs::rename(target, old)?;
    }
    let result = std::fs::rename(new, target);
    if result.is_err() && had_target {
        std::fs::rename(old, target)?;
    }
    result
}

fn check_folder(folder: &Path) {
    let installed = std::env::var_os("KYRO_HOME").and_then(|home| std::fs::canonicalize(home).ok());
    if installed.is_some() && installed == std::fs::canonicalize(folder.join(".kyro")).ok() {
        fail(
            "kyro itself is installed in the '.kyro' of this folder. create the project in another folder.",
        );
    }
}

fn print_kept(file: &str) {
    println!("\x1b[1;33mwarning\x1b[0m: '{file}' already exists, so it was kept.");
}

fn installed_library() -> Option<PathBuf> {
    let home = std::env::var_os("KYRO_HOME").map(PathBuf::from);
    let beside = std::env::current_exe().ok()?.with_file_name("");
    let mut libraries = home
        .into_iter()
        .chain([beside])
        .map(|home| home.join("lib"));
    libraries.find(|library| library.is_dir())
}

fn ignore_folder(folder: &Path) -> std::io::Result<()> {
    let path = folder.join(".gitignore");
    let mut text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let mut lines = text.lines();
    if lines.any(|line| line.trim().trim_matches('/') == ".kyro") {
        return Ok(());
    }
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(".kyro/\n");
    std::fs::write(&path, text)?;
    println!("\x1b[1;32msuccess\x1b[0m: added '.kyro/' to '.gitignore'.");
    Ok(())
}

pub fn print_version() {
    println!("\x1b[1;33mkyro\x1b[0m version \x1b[1m{}\x1b[0m", VERSION);
}

pub fn format_code(specific_file: Option<&str>) -> std::io::Result<()> {
    let mut files = Vec::new();

    if let Some(file) = specific_file {
        files.push(file.to_string());
    } else {
        for entry in std::fs::read_dir(".")? {
            let path = entry?.path();
            let is_kyro = path
                .extension()
                .is_some_and(|ext| ext == "kyro" || ext == "ky");
            if path.is_file()
                && is_kyro
                && let Some(name) = path.file_name().and_then(|n| n.to_str())
            {
                files.push(name.to_string());
            }
        }
        files.sort();
    }

    if files.is_empty() {
        println!("\x1b[1;33mwarning\x1b[0m: no .kyro or .ky files found to format.");
        return Ok(());
    }

    let mut kyro = Kyro::new();
    let mut failed = !kyro.run("formatter.kyro", FORMATTER_SRC);

    for file in &files {
        println!("formatting {file}...");
        let source = match std::fs::read_to_string(file) {
            Ok(source) => source,
            Err(error) => {
                eprintln!("\x1b[1;31merror\x1b[0m: could not read '{file}': {error}");
                failed = true;
                continue;
            }
        };
        let path = file
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace("${", "$\" + \"{");
        let formatted = Kyro::parse(file, &source).is_some()
            && kyro.run("formatter.kyro", &format!("format_file(\"{path}\");"));
        failed |= !formatted;
    }

    if failed {
        std::process::exit(70);
    }
    println!("\x1b[1;32msuccess\x1b[0m: all source files formatted successfully.");
    Ok(())
}
