use zed_extension_api::{
    self as zed, Command, LanguageServerId, Result, Worktree, settings::LspSettings,
};

struct Kyro;

impl zed::Extension for Kyro {
    fn new() -> Self {
        Self
    }

    fn language_server_command(
        &mut self,
        id: &LanguageServerId,
        worktree: &Worktree,
    ) -> Result<Command> {
        let settings = LspSettings::for_worktree(id.as_ref(), worktree)?;
        let binary = settings.binary;
        let configured = binary.as_ref().and_then(|binary| binary.path.clone());
        let args = binary.and_then(|binary| binary.arguments);

        let command = configured
            .or_else(|| worktree.which("kyro"))
            .ok_or("Install Kyro and add it to PATH, or set `lsp.kyro.binary.path`.")?;
        Ok(Command {
            command,
            args: args.unwrap_or_else(|| vec!["lsp".to_string()]),
            env: worktree.shell_env(),
        })
    }
}

zed::register_extension!(Kyro);
