mod help;
mod interpreter;
mod kyro;
mod parser;
mod primitives;
mod stdlib;

use kyro::Kyro;

fn main() -> std::io::Result<()> {
    let mut kyro = Kyro::new();
    let args: Vec<String> = std::env::args().collect();
    let arg_slices: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

    match arg_slices.as_slice() {
        [_] => {
            kyro.run_prompt()?;
        }
        [_, "help" | "--help" | "-h"] => {
            help::print_help();
        }
        [_, "--version" | "-v"] => {
            help::print_version();
        }
        [_, "init"] => {
            help::init_project()?;
        }
        [_, "fmt"] => {
            help::format_code(None)?;
        }
        [_, "fmt", path] => {
            help::format_code(Some(path))?;
        }
        [_, file_path, ..] => {
            kyro.run_file(file_path)?;
        }
        _ => {
            kyro.run_prompt()?;
        }
    }

    Ok(())
}
