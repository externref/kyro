mod bundle;
mod diagnostics;
mod help;
mod interpreter;
mod kyro;
mod launch;
mod lsp;
mod parser;
mod primitives;
mod project;
mod stdlib;
#[cfg(windows)]
mod version_info;

use bundle::Bundle;
use diagnostics::fail;
use kyro::Kyro;
use project::Project;

fn enter_project() {
    let project = Project::here();
    let entered = project.and_then(|project| project.map_or(Ok(()), |project| project.enter()));
    if let Err(message) = entered {
        fail(&message);
    }
}

fn main() -> std::io::Result<()> {
    let mut kyro = Kyro::new();
    if let Some(bundle) = Bundle::of_this_program()? {
        kyro.run_bundle(bundle);
        return Ok(());
    }

    let args: Vec<String> = std::env::args().collect();
    let arg_slices: Vec<&str> = args.iter().map(|s| s.as_str()).collect();

    match arg_slices.as_slice() {
        [_] => {
            enter_project();
            kyro.run_prompt()?;
        }
        [_, "help" | "--help" | "-h"] => {
            help::print_help();
        }
        [_, "--version" | "-v"] => {
            if let Ok(Some(project)) = Project::here()
                && project.has_program()
            {
                enter_project();
            }
            help::print_version();
        }
        [_, "init"] => {
            help::init_project()?;
        }
        [_, "sync"] => {
            help::sync_project()?;
        }
        [_, "fmt"] => {
            enter_project();
            help::format_code(None)?;
        }
        [_, "fmt", path] => {
            enter_project();
            help::format_code(Some(path))?;
        }
        [_, "run", ..] => {
            kyro.run_project()?;
        }
        [_, "build", arguments @ ..] => {
            bundle::build(arguments);
        }
        [_, "lsp", ..] => {
            lsp::run(kyro)?;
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
