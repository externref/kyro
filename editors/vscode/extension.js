const { execFile } = require("child_process");
const fs = require("fs");
const os = require("os");
const path = require("path");
const { promisify } = require("util");
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

let client;

function findServer() {
    const configured = vscode.workspace.getConfiguration("kyro").get("server.path");
    if (configured) {
        return configured;
    }
    const name = process.platform === "win32" ? "kyro.exe" : "kyro";
    const folders = [process.env.KYRO_HOME, path.join(os.homedir(), ".kyro")];
    const programs = folders.filter(Boolean).map((folder) => path.join(folder, name));
    return programs.find((program) => fs.existsSync(program)) ?? "kyro";
}

function environment(command) {
    const home = path.dirname(command);
    if (process.env.KYRO_HOME || !fs.existsSync(path.join(home, "lib"))) {
        return process.env;
    }
    return { ...process.env, KYRO_HOME: home };
}

async function start() {
    const command = findServer();
    const cwd = vscode.workspace.workspaceFolders?.[0]?.uri.fsPath;
    client = new LanguageClient(
        "kyro",
        "Kyro",
        { command, args: ["lsp"], options: { cwd, env: environment(command) } },
        {
            documentSelector: [{ language: "kyro" }],
            synchronize: {
                fileEvents: vscode.workspace.createFileSystemWatcher("**/*.{kyro,ky}"),
            },
        }
    );
    try {
        await client.start();
    } catch (error) {
        client = undefined;
        vscode.window.showErrorMessage(
            `Could not run '${command} lsp'. Install the latest version of Kyro, ` +
                `or set 'kyro.server.path'. (${error.message ?? error})`
        );
    }
}

async function stop() {
    const running = client;
    client = undefined;
    await running?.dispose();
}

async function formatFile() {
    const editor = vscode.window.activeTextEditor;
    if (editor?.document.languageId !== "kyro") {
        vscode.window.showErrorMessage("Open a Kyro file to format it.");
        return;
    }
    if (!client) {
        vscode.window.showErrorMessage("The Kyro language server isn't running.");
        return;
    }
    const { document, options } = editor;
    const { version } = document;
    const edits = await client.sendRequest("textDocument/formatting", {
        textDocument: { uri: client.code2ProtocolConverter.asUri(document.uri) },
        options: { tabSize: options.tabSize, insertSpaces: options.insertSpaces },
    });
    if (!edits) {
        vscode.window.showErrorMessage("Fix the syntax errors in this file to format it.");
        return;
    }
    if (edits.length === 0 || document.version !== version) {
        return;
    }
    const change = new vscode.WorkspaceEdit();
    change.set(document.uri, await client.protocol2CodeConverter.asTextEdits(edits));
    await vscode.workspace.applyEdit(change);
}

async function initProject() {
    const folders = vscode.workspace.workspaceFolders ?? [];
    const folder = folders.length > 1 ? await vscode.window.showWorkspaceFolderPick() : folders[0];
    if (!folder) {
        if (folders.length === 0) {
            vscode.window.showErrorMessage("Open a folder to create a Kyro project in it.");
        }
        return;
    }
    const cwd = folder.uri.fsPath;
    const main = path.join(cwd, "main.kyro");
    if (fs.existsSync(main)) {
        vscode.window.showWarningMessage("This folder already has a 'main.kyro', so it was kept.");
    } else {
        const command = findServer();
        try {
            await promisify(execFile)(command, ["init"], { cwd });
        } catch (error) {
            vscode.window.showErrorMessage(`Could not run '${command} init'. (${error.message})`);
            return;
        }
    }
    await vscode.window.showTextDocument(vscode.Uri.file(main));
}

async function activate(context) {
    const restart = async () => {
        await stop();
        await start();
    };
    context.subscriptions.push(
        vscode.commands.registerCommand("kyro.formatFile", formatFile),
        vscode.commands.registerCommand("kyro.initProject", initProject),
        vscode.commands.registerCommand("kyro.restartServer", restart),
        vscode.workspace.onDidChangeConfiguration((event) => {
            if (event.affectsConfiguration("kyro.server.path")) {
                return restart();
            }
        })
    );
    await start();
}

module.exports = { activate, deactivate: stop };
