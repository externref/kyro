use crate::kyro::Kyro;

pub const FORMATTER_SRC: &str = include_str!("formatter.kyro");
const VERSION: &str = include_str!(".version");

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
        "  kyro \x1b[1mbuild <file.kyro>\x1b[0m   \x1b[90mbuild an executable from a script\x1b[0m"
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
        "  \x1b[1minit\x1b[0m    creates a standard directory layout with a default 'main.kyro'"
    );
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
    std::fs::write("main.kyro", default_main)?;
    println!("\x1b[1;32msuccess\x1b[0m: initialized a new kyro project with 'main.kyro'.");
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
