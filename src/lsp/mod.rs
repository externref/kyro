mod analysis;
mod builtins;
mod cursor;
mod features;
mod types;
mod workspace;

use crate::{help::FORMATTER_SRC, interpreter::value::Value, kyro::Kyro};
use analysis::Analysis;
use serde_json::{Value as Json, json};
use std::{
    io::{BufRead, Read, Write},
    path::Path,
    rc::Rc,
    sync::mpsc,
};
use workspace::{Workspace, file_of_uri};

const METHOD_NOT_FOUND: i32 = -32601;
const INVALID_REQUEST: i32 = -32600;
const REQUEST_FAILED: i32 = -32803;

type Answer = Result<Json, (i32, String)>;

pub fn run(kyro: Kyro) -> std::io::Result<()> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Ok(Some(message)) = read_message(&mut input) {
            if sender.send(message).is_err() {
                break;
            }
        }
    });

    let mut server = Server::new(kyro);
    while let Ok(message) = receiver.recv() {
        let mut next = Some(message);
        while let Some(message) = next {
            if message["method"] == "exit" {
                std::process::exit(i32::from(!server.is_shut_down));
            }
            server.handle(&message)?;
            next = receiver.try_recv().ok();
        }
        // done after all waiting messages, so that fast typing doesn't queue up work
        server.publish_diagnostics()?;
    }
    Ok(())
}

fn read_message(input: &mut impl BufRead) -> std::io::Result<Option<Json>> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        if input.read_line(&mut line)? == 0 {
            return Ok(None);
        }
        let line = line.trim();
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut content = Vec::new();
    input.take(length).read_to_end(&mut content)?;
    Ok(Some(serde_json::from_slice(&content).unwrap_or(Json::Null)))
}

fn send(message: &Json) -> std::io::Result<()> {
    let text = message.to_string();
    let mut output = std::io::stdout().lock();
    write!(output, "Content-Length: {}\r\n\r\n{text}", text.len())?;
    output.flush()
}

struct Server {
    kyro: Kyro,
    workspace: Workspace,
    is_shut_down: bool,
    needs_diagnostics: bool,
}

impl Server {
    fn new(mut kyro: Kyro) -> Self {
        let workspace = Workspace::new(&mut kyro);
        kyro.run("formatter.kyro", FORMATTER_SRC);
        Self {
            kyro,
            workspace,
            is_shut_down: false,
            needs_diagnostics: false,
        }
    }

    fn handle(&mut self, message: &Json) -> std::io::Result<()> {
        self.workspace.begin_message();
        let Some(method) = message["method"].as_str() else {
            return Ok(());
        };
        let params = &message["params"];
        let Some(id) = message.get("id") else {
            self.notification(method, params);
            return Ok(());
        };
        let answer = if self.is_shut_down {
            Err((INVALID_REQUEST, "The server is shutting down.".to_string()))
        } else {
            self.request(method, params)
        };
        send(&match answer {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, message)) => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": code, "message": message},
            }),
        })
    }

    fn notification(&mut self, method: &str, params: &Json) {
        let document = &params["textDocument"];
        let uri = document["uri"].as_str().unwrap_or_default();
        match method {
            "textDocument/didOpen" => {
                let text = document["text"].as_str().unwrap_or_default();
                self.workspace.set_text(uri, text.to_string());
            }
            "textDocument/didChange" => {
                let changes = params["contentChanges"].as_array();
                let last = changes.and_then(|changes| changes.last());
                if let Some(text) = last.and_then(|change| change["text"].as_str()) {
                    self.workspace.set_text(uri, text.to_string());
                }
            }
            "textDocument/didClose" => {
                self.workspace.close(uri);
                let _ = send(&json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {"uri": uri, "diagnostics": []},
                }));
            }
            "textDocument/didSave" | "workspace/didChangeWatchedFiles" => {}
            "workspace/didChangeWorkspaceFolders" => {
                let event = &params["event"];
                let removed = folders(&event["removed"]);
                self.workspace.roots.retain(|root| !removed.contains(root));
                self.workspace.roots.extend(folders(&event["added"]));
            }
            _ => return,
        }
        self.needs_diagnostics = true;
    }

    fn request(&mut self, method: &str, params: &Json) -> Answer {
        match method {
            "initialize" => return Ok(self.initialize(params)),
            "shutdown" => {
                self.is_shut_down = true;
                return Ok(Json::Null);
            }
            "workspace/symbol" => {
                let query = params["query"].as_str().unwrap_or_default();
                return Ok(self.workspace.workspace_symbols(query));
            }
            _ => {}
        }

        let uri = params["textDocument"]["uri"].as_str().unwrap_or_default();
        let file = file_of_uri(uri);
        if method == "textDocument/formatting" {
            return Ok(self.format(&file, &params["options"]).unwrap_or(Json::Null));
        }
        let Some(analysis) = self.workspace.analysis(&file) else {
            return match method.starts_with("textDocument/") {
                true => Ok(Json::Null),
                false => Err((METHOD_NOT_FOUND, format!("Unknown method '{method}'."))),
            };
        };
        self.document_request(method, params, &analysis)
    }

    fn document_request(&self, method: &str, params: &Json, analysis: &Rc<Analysis>) -> Answer {
        let workspace = &self.workspace;
        let position = analysis.editor_position(&params["position"]);
        let failed = |message: String| (REQUEST_FAILED, message);
        let result = match method {
            "textDocument/completion" => {
                let trigger = params["context"]["triggerCharacter"].as_str();
                workspace.completion(analysis, position, trigger)
            }
            "textDocument/hover" => workspace.hover(analysis, position),
            "textDocument/signatureHelp" => workspace.signature_help(analysis, position),
            "textDocument/definition" => workspace.definition(analysis, position),
            "textDocument/references" => {
                let with_declaration = params["context"]["includeDeclaration"] != false;
                workspace.references(analysis, position, with_declaration)
            }
            "textDocument/documentHighlight" => workspace.highlights(analysis, position),
            "textDocument/documentSymbol" => Some(workspace.document_symbols(analysis)),
            "textDocument/prepareRename" => {
                let result = workspace.prepare_rename(analysis, position);
                return result.map_err(failed);
            }
            "textDocument/rename" => {
                let name = params["newName"].as_str().unwrap_or_default();
                let result = workspace.rename(analysis, position, name);
                return result.map_err(failed);
            }
            _ => return Err((METHOD_NOT_FOUND, format!("Unknown method '{method}'."))),
        };
        Ok(result.unwrap_or(Json::Null))
    }

    fn initialize(&mut self, params: &Json) -> Json {
        self.workspace.roots = folders(&params["workspaceFolders"]);
        if self.workspace.roots.is_empty()
            && let Some(uri) = params["rootUri"].as_str()
        {
            self.workspace.roots.push((&*file_of_uri(uri)).into());
        }
        json!({
            "capabilities": {
                "textDocumentSync": {"openClose": true, "change": 1, "save": true},
                "completionProvider": {"triggerCharacters": [".", "\"", ":", "/"]},
                "signatureHelpProvider": {"triggerCharacters": ["(", ","]},
                "hoverProvider": true,
                "definitionProvider": true,
                "referencesProvider": true,
                "documentHighlightProvider": true,
                "documentSymbolProvider": true,
                "workspaceSymbolProvider": true,
                "documentFormattingProvider": true,
                "renameProvider": {"prepareProvider": true},
                "workspace": {
                    "workspaceFolders": {"supported": true, "changeNotifications": true},
                },
            },
            "serverInfo": {"name": "kyro", "version": env!("CARGO_PKG_VERSION")},
        })
    }

    fn publish_diagnostics(&mut self) -> std::io::Result<()> {
        if !std::mem::take(&mut self.needs_diagnostics) {
            return Ok(());
        }
        for (file, document) in &self.workspace.open {
            if let Some(analysis) = self.workspace.analysis(file) {
                let diagnostics = self.workspace.diagnostics(&analysis);
                send(&json!({
                    "jsonrpc": "2.0",
                    "method": "textDocument/publishDiagnostics",
                    "params": {"uri": document.uri, "diagnostics": diagnostics},
                }))?;
            }
        }
        Ok(())
    }

    fn format(&mut self, file: &str, options: &Json) -> Option<Json> {
        let analysis = self.workspace.analysis(file)?;
        if analysis.is_broken {
            return None;
        }
        let text = self.workspace.open.get(file)?.text.clone();
        let config = format_config(Path::new(file), options);
        let config = [
            ("tab_width", Value::Number(config.0)),
            ("use_tabs", Value::Bool(config.1)),
        ];
        let config = config.map(|(name, value)| (name.to_string(), value));

        let globals = self.kyro.interpreter().globals();
        let define = |name: &str, value| globals.borrow_mut().define(name.to_string(), value);
        define("lsp_source", Value::String(text.clone()));
        define("lsp_config", Value::dict(config.into_iter().collect()));
        let is_formatted = (self.kyro).run(
            "formatter.kyro",
            "var lsp_result = format_source(lsp_source, lsp_config);",
        );
        let result = globals.borrow().get("lsp_result");
        for name in ["lsp_source", "lsp_config", "lsp_result"] {
            globals.borrow_mut().define(name.to_string(), Value::Nil);
        }
        match result {
            Some(Value::String(formatted)) if is_formatted && formatted != text => {
                let everything = (analysis.position(0), analysis.end());
                let range = analysis.range_to_editor(everything);
                Some(json!([{"range": range, "newText": formatted}]))
            }
            _ => Some(json!([])),
        }
    }
}

fn folders(list: &Json) -> Vec<std::path::PathBuf> {
    let uris = list.as_array().into_iter().flatten();
    uris.filter_map(|folder| folder["uri"].as_str())
        .map(|uri| (&*file_of_uri(uri)).into())
        .collect()
}

// `.kyrofmt.json` in a folder above the file goes before the settings of the editor
fn format_config(file: &Path, options: &Json) -> (f64, bool) {
    let found = file
        .ancestors()
        .skip(1)
        .find_map(|folder| std::fs::read_to_string(folder.join(".kyrofmt.json")).ok());
    if let Some(text) = found {
        let config: Json = serde_json::from_str(&text).unwrap_or(Json::Null);
        return (
            config["tab_width"].as_f64().unwrap_or(4.0),
            config["use_tabs"].as_bool().unwrap_or(false),
        );
    }
    (
        options["tabSize"].as_f64().unwrap_or(4.0),
        options["insertSpaces"] == false,
    )
}
