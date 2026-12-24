// Runs inside a real VS Code, against the real engine with a fake model.
const assert = require('node:assert/strict');
const { readFileSync, writeFileSync } = require('node:fs');
const vscode = require('vscode');

exports.run = async () => {
  let result = 'ok';
  try { await all(); } catch (err) { result = String(err?.stack ?? err); }
  writeFileSync(process.env.EMINENT_TEST_RESULT, result);
};
async function all() {
  const said = [];
  vscode.window.showInformationMessage = async (text, options) => { said.push(text); return options?.modal ? (/change/.test(text) ? 'Allow Changes' : 'Allow Reading') : undefined; };
  vscode.window.showErrorMessage = async (text) => { said.push('ERROR ' + text); };
  const { reviews, chat } = await vscode.extensions.getExtension('eminent-local.eminent').activate();
  const file = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'notes.txt');

  await vscode.commands.executeCommand('eminent.review');
  assert.equal(reviews.threads.length, 1, said.join(' | '));
  assert.equal(reviews.threads[0].range.start.line, 1);
  assert.equal(vscode.languages.getDiagnostics(file)[0].message, 'Wrong word');
  assert.match(said[0], /May EminentAI read/);

  await vscode.window.showTextDocument(file);
  const answer = await chat.ask('hello', true);
  assert.equal(chat.error, '');
  assert.equal(answer, 'Reply from **fake:1b** with `code`.');
  assert.deepEqual(chat.messages[0].files.map((f) => f.name), ['notes.txt']);
  assert.match(chat.messages[0].files[0].text, /line 2: Wrong word/);
  assert.match(await chat.ask('a slow one', false), /^Line 1 of the reply\.[^]*Line 60 of the reply\.$/);
  await vscode.commands.executeCommand('eminent.followUp', reviews.threads[0]);

  const editor = await vscode.window.showTextDocument(file);
  await editor.edit((e) => e.insert(new vscode.Position(0, 0), 'x'));
  await vscode.commands.executeCommand('eminent.apply', reviews.threads[0]);
  assert.match(said.at(-1), /Save the file first/);
  await vscode.commands.executeCommand('undo');
  await editor.document.save();
  await vscode.commands.executeCommand('eminent.apply', reviews.threads[0]);
  assert.equal(readFileSync(file.fsPath, 'utf8'), 'start\nthe end\n', said.join(' | '));
  assert.equal(reviews.threads.length, 0);
  assert.equal(vscode.languages.getDiagnostics(file).length, 0);

  writeFileSync(file.fsPath, 'start\nteh end\n');
  await vscode.commands.executeCommand('eminent.review');
  await vscode.commands.executeCommand('eminent.dismiss', reviews.threads[0]);
  assert.equal(reviews.threads.length, 0);

  await vscode.commands.executeCommand('eminent.app');
  const tabs = () => vscode.window.tabGroups.all.flatMap((g) => g.tabs).map((t) => t.label);
  for (let i = 0; i < 100 && !tabs().some((t) => /EminentAI/.test(t)); i++) await new Promise((r) => setTimeout(r, 100));
  assert.ok(tabs().some((t) => /EminentAI/.test(t)), 'the title of the app is on a tab: ' + tabs().join(' | '));
  const before = tabs().length;
  await vscode.commands.executeCommand('eminent.app');
  assert.equal(tabs().length, before, 'the same tab is used again');

  const secret = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, '.env');
  writeFileSync(secret.fsPath, 'A=1');
  await vscode.window.showTextDocument(secret);
  await chat.ask('hello', true);
  assert.deepEqual(chat.messages.at(-2).files, [], 'a file with secrets stays out');
  await vscode.workspace.getConfiguration('eminent').update('port', 9, vscode.ConfigurationTarget.Global);
  await vscode.commands.executeCommand('eminent.review');
  assert.match(said.at(-1), /engine does not answer/);
}
