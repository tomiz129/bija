const vscode = require("vscode");
const { execFile } = require("node:child_process");

// A saved document is needed for import resolution. Structure uses the
// current buffer so moving a dot takes effect before the next save.
function inspect(doc, args, token) {
    if (!vscode.workspace.isTrusted || token.isCancellationRequested) return Promise.resolve([]);
    const version = doc.version;
    const compiler = vscode.workspace.getConfiguration("bija").get("compilerPath", "bija");
    return new Promise(resolve => {
        const child = execFile(compiler, args, {
            encoding: "utf8", maxBuffer: 16 * 1024 * 1024, timeout: 15000
        }, (error, output) => {
            cancel.dispose();
            if (error || token.isCancellationRequested || doc.version !== version) return resolve([]);
            resolve(output.split(/\r?\n/).filter(Boolean));
        });
        const cancel = token.onCancellationRequested(() => child.kill());
        child.stdin.on("error", () => {});
        child.stdin.end(args[0] === "blocks" ? doc.getText() : "");
    });
}

async function blocks(doc, token) {
    const rows = await inspect(doc, ["blocks", "-"], token);
    return rows.map(row => row.split(" ").map(n => Number(n) - 1))
        .filter(([start, end]) => start >= 0 && start < end && end < doc.lineCount);
}

exports.activate = context => {
    const changed = new vscode.EventEmitter();
    context.subscriptions.push(changed, vscode.workspace.onDidSaveTextDocument(doc => {
        if (doc.languageId === "bija") changed.fire();
    }));
    context.subscriptions.push(vscode.languages.registerFoldingRangeProvider("bija", {
        async provideFoldingRanges(doc, _, token) {
            return (await blocks(doc, token)).map(([start, end]) => new vscode.FoldingRange(start, end));
        }
    }));
    context.subscriptions.push(vscode.languages.registerInlayHintsProvider("bija", {
        onDidChangeInlayHints: changed.event,
        async provideInlayHints(doc, range, token) {
            const version = doc.version;
            const hints = [];
            const add = (pos, label) => {
                if (!range.contains(pos)) return;
                const hint = new vscode.InlayHint(pos, label, vscode.InlayHintKind.Type);
                hint.paddingLeft = true;
                hints.push(hint);
            };
            const pairs = await blocks(doc, token);
            if (token.isCancellationRequested || version !== doc.version) return [];
            for (const [start, end] of pairs) {
                if (end - start < 6 || doc.lineAt(end).text.trim() !== ".") continue;
                const header = doc.lineAt(start).text.trim().replace(/:$/, "");
                add(doc.lineAt(end).range.end, "↖ " + header.slice(0, 48));
            }
            if (doc.isDirty || doc.uri.scheme !== "file") return hints;
            const rows = await inspect(doc, ["hints", doc.uri.fsPath], token);
            if (token.isCancellationRequested || version !== doc.version) return [];
            for (const row of rows) {
                const [line, column, label] = row.split("\t");
                if (!label || !(line > 0 && line <= doc.lineCount)) continue;
                const text = doc.lineAt(line - 1).text;
                // The compiler reports Unicode scalar offsets, VS Code uses UTF-16.
                const offset = column === "0" ? text.length : Array.from(text).slice(0, column - 1).join("").length;
                add(new vscode.Position(line - 1, offset), label);
            }
            return hints;
        }
    }));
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
