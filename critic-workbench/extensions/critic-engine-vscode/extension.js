'use strict';

// Critic Engine extension (TODO T-I.15). Minimal on purpose:
// it owns no rule logic at all. On save, and on the two
// commands, it runs the critic-engine CLI (the Go host of the
// shared critic_engine.wasm) with -format json and turns the
// engine findings into editor diagnostics. The CLI exit code
// is deliberately ignored here: findings are information in
// the editor, not a gate; the pre-commit hook is the gate.

const vscode = require('vscode');
const cp = require('child_process');
const path = require('path');

let diagnostics;
let output;

function config() {
  return vscode.workspace.getConfiguration('criticEngine');
}

function cliArgs(extra) {
  const cfg = config();
  const args = ['-format', 'json', '-fail-on', 'never'];
  const wasm = cfg.get('wasmPath');
  if (wasm) {
    args.push('-wasm', wasm);
  }
  const bundle = cfg.get('bundlePath');
  if (bundle) {
    args.push('-bundle', bundle);
  }
  return args.concat(extra);
}

// runEngine executes the CLI over the given paths with cwd as
// the scan root, and resolves with the parsed EvalResult (or
// null when the run failed, with the reason in the output
// channel). Paths are passed relative to cwd so findings name
// workspace-relative files the diagnostics can attach to.
function runEngine(cwd, paths) {
  const bin = config().get('cliPath') || 'critic-engine';
  return new Promise((resolve) => {
    cp.execFile(
      bin,
      cliArgs(paths),
      { cwd, maxBuffer: 64 * 1024 * 1024 },
      (err, stdout, stderr) => {
        if (stderr) {
          output.append(stderr);
        }
        if (err && !stdout) {
          output.appendLine(
            'critic-engine: run failed: ' + err.message +
              ' (is the CLI built and criticEngine.cliPath right?)'
          );
          resolve(null);
          return;
        }
        try {
          resolve(JSON.parse(stdout));
        } catch (parseErr) {
          output.appendLine(
            'critic-engine: unparsable CLI output: ' + parseErr.message
          );
          resolve(null);
        }
      }
    );
  });
}

function severityOf(word) {
  switch ((word || '').toLowerCase()) {
    case 'critical':
    case 'high':
      return vscode.DiagnosticSeverity.Error;
    case 'medium':
      return vscode.DiagnosticSeverity.Warning;
    default:
      return vscode.DiagnosticSeverity.Information;
  }
}

// applyFindings replaces the diagnostics of every file the
// scan covered. Findings carry workspace-relative paths and
// 1-based lines; the quote is matched inside the line when
// possible so the squiggle lands on the offending text, and
// falls back to the whole line.
async function applyFindings(root, result, coveredUris) {
  const byFile = new Map();
  for (const uri of coveredUris) {
    byFile.set(uri.fsPath, { uri, list: [] });
  }
  for (const f of result.findings || []) {
    const abs = path.resolve(root, f.path);
    if (!byFile.has(abs)) {
      byFile.set(abs, { uri: vscode.Uri.file(abs), list: [] });
    }
    byFile.get(abs).list.push(f);
  }
  for (const { uri, list } of byFile.values()) {
    const doc = await vscode.workspace.openTextDocument(uri);
    const diags = list.map((f) => {
      const lineIdx = Math.max(0, (f.line || 1) - 1);
      const lineText = lineIdx < doc.lineCount ? doc.lineAt(lineIdx).text : '';
      let range = new vscode.Range(lineIdx, 0, lineIdx, lineText.length);
      if (f.quote) {
        const at = lineText.indexOf(f.quote.trim());
        if (at >= 0) {
          range = new vscode.Range(
            lineIdx,
            at,
            lineIdx,
            at + f.quote.trim().length
          );
        }
      }
      const d = new vscode.Diagnostic(
        range,
        (f.title ? f.title + ': ' : '') + (f.message || f.rule_id),
        severityOf(f.severity)
      );
      d.source = 'critic-engine';
      d.code = f.rule_id;
      return d;
    });
    diagnostics.set(uri, diags);
  }
}

async function scanFile(doc) {
  const root = vscode.workspace.getWorkspaceFolder(doc.uri)?.uri.fsPath;
  if (!root) {
    return;
  }
  const rel = path.relative(root, doc.uri.fsPath);
  const result = await runEngine(root, [rel]);
  if (result) {
    await applyFindings(root, result, [doc.uri]);
  }
}

async function scanWorkspace() {
  const folders = vscode.workspace.workspaceFolders || [];
  for (const folder of folders) {
    const root = folder.uri.fsPath;
    const result = await runEngine(root, ['.']);
    if (result) {
      await applyFindings(root, result, []);
    }
  }
}

function activate(context) {
  diagnostics = vscode.languages.createDiagnosticCollection('critic-engine');
  output = vscode.window.createOutputChannel('Critic Engine');
  context.subscriptions.push(diagnostics, output);

  context.subscriptions.push(
    vscode.commands.registerCommand('criticEngine.scanFile', async () => {
      const editor = vscode.window.activeTextEditor;
      if (editor) {
        await scanFile(editor.document);
      }
    }),
    vscode.commands.registerCommand('criticEngine.scanWorkspace', scanWorkspace),
    vscode.workspace.onDidSaveTextDocument(async (doc) => {
      if (config().get('scanOnSave') && doc.uri.scheme === 'file') {
        await scanFile(doc);
      }
    })
  );
}

function deactivate() {}

module.exports = { activate, deactivate };
