const vscode = require("vscode");
const { execFile } = require("node:child_process");

exports.activate = context => {
    context.subscriptions.push(vscode.languages.registerDocumentFormattingEditProvider("bija", {
        provideDocumentFormattingEdits(doc, options, token) {
            if (!vscode.workspace.isTrusted || token.isCancellationRequested) return [];
            const compiler = vscode.workspace.getConfiguration("bija").get("compilerPath", "bija");
            const source = doc.getText();
            const version = doc.version;
            return new Promise((resolve, reject) => {
                // Use the editor buffer, never save or execute the user's program.
                const child = execFile(compiler, ["fmt", "-"], {
                    encoding: "utf8", maxBuffer: 16 * 1024 * 1024, timeout: 15000
                }, (error, output, stderr) => {
                    cancel.dispose();
                    if (token.isCancellationRequested || doc.version !== version) return resolve([]);
                    if (error) return reject(new Error(stderr.trim() || error.message));
                    if (!output && source.trim()) return reject(new Error("Empty formatter output"));
                    if (output === source) return resolve([]);
                    const all = new vscode.Range(doc.positionAt(0), doc.positionAt(source.length));
                    resolve([vscode.TextEdit.replace(all, output)]);
                });
                const cancel = token.onCancellationRequested(() => child.kill());
                child.stdin.on("error", reject);
                child.stdin.end(source);
            });
        }
    }));
};
