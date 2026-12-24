// Runs inside a real VS Code, against the real engine with a fake model.
const assert = require('node:assert/strict');
const { existsSync, readFileSync, writeFileSync } = require('node:fs');
const vscode = require('vscode');

exports.run = async () => {
  let result = 'ok';
  try { await all(); } catch (err) { result = String(err?.stack ?? err); }
  writeFileSync(process.env.EOMARA_TEST_RESULT, result);
};
async function all() {
  const said = [];
  vscode.window.showInformationMessage = async (text, options) => { said.push(text); return options?.modal ? (/change/.test(text) ? 'Allow Changes' : 'Allow Reading') : undefined; };
  vscode.window.showErrorMessage = async (text) => { said.push('ERROR ' + text); };
  const { reviews, chat } = await vscode.extensions.getExtension('eomara.eomara').activate();
  const file = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'notes.txt');

  await vscode.commands.executeCommand('eomara.review');
  assert.equal(reviews.threads.length, 1, said.join(' | '));
  assert.equal(reviews.threads[0].range.start.line, 1);
  assert.equal(vscode.languages.getDiagnostics(file)[0].message, 'Wrong word');
  assert.match(said[0], /May Eomara AI read/);

  await vscode.window.showTextDocument(file);
  const answer = await chat.ask('hello', true);
  assert.equal(chat.error, '');
  assert.equal(answer, 'Reply from **fake:1b** with `code`.');
  assert.deepEqual(chat.messages[0].files.map((f) => f.name), ['notes.txt']);
  assert.match(chat.messages[0].files[0].text, /line 2: Wrong word/);
  assert.match(await chat.ask('a slow one', false), /^Line 1 of the reply\.[^]*Line 60 of the reply\.$/);
  await vscode.commands.executeCommand('eomara.followUp', reviews.threads[0]);

  const editor = await vscode.window.showTextDocument(file);
  await editor.edit((e) => e.insert(new vscode.Position(0, 0), 'x'));
  await vscode.commands.executeCommand('eomara.apply', reviews.threads[0]);
  assert.match(said.at(-1), /Save the file first/);
  await vscode.commands.executeCommand('undo');
  await editor.document.save();
  await vscode.commands.executeCommand('eomara.apply', reviews.threads[0]);
  assert.equal(readFileSync(file.fsPath, 'utf8'), 'start\nthe end\n', said.join(' | '));
  assert.equal(reviews.threads.length, 0);
  assert.equal(vscode.languages.getDiagnostics(file).length, 0);

  writeFileSync(file.fsPath, 'start\nteh end\n');
  await vscode.commands.executeCommand('eomara.review');
  await vscode.commands.executeCommand('eomara.dismiss', reviews.threads[0]);
  assert.equal(reviews.threads.length, 0);

  // An agent task: the change waits as a diff, a refused one is not written, and a plan changes nothing.
  const until = async (ok, what) => { for (let i = 0; i < 150; i++) { if (ok()) return; await new Promise((r) => setTimeout(r, 100)); } assert.fail(what + ': ' + chat.error); };
  const made = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'made.txt').fsPath;
  for (const yes of [false, true]) {
    chat.agent.forget();
    const task = chat.task('write made.txt: by the agent', 'ask');
    await until(() => chat.agent.run?.pending_approval, 'the agent asks');
    await until(() => vscode.window.tabGroups.all.flatMap((g) => g.tabs).some((t) => t.label === 'made.txt (proposed)'), 'the change is shown as a diff');
    assert.equal(existsSync(made), false);
    await chat.agent.decide(yes);
    assert.equal((await task).state, 'done', chat.error);
    assert.equal(existsSync(made), yes);
  }
  assert.equal(readFileSync(made, 'utf8'), 'by the agent\nsecond line');
  chat.agent.forget();
  assert.equal((await chat.task('write plan.txt: x', 'plan')).mode, 'plan');
  assert.equal(existsSync(made.replace('made', 'plan')), false);
  chat.agent.forget();
  assert.equal((await chat.task('write edits.txt: x', 'edits')).state, 'done', chat.error);
  assert.equal(existsSync(made.replace('made', 'edits')), true);
  chat.agent.forget();
  assert.equal((await chat.task('write auto.txt: x', 'auto')).state, 'done', chat.error);
  assert.equal(existsSync(made.replace('made', 'auto')), true);
  chat.agent.forget();
  assert.equal((await chat.task('write turbo.txt: x', 'turbo')).state, 'done', chat.error);
  assert.equal(existsSync(made.replace('made', 'turbo')), true);

  // Model catalog refresh and file attachment handling (including secret file blocking).
  const catalog = await chat.refreshModels();
  assert.ok(catalog.models.length >= 1, 'models loaded from engine');
  chat.addAttachments([
    { name: 'extra.ts', kind: 'file', text: 'export const x = 1;' },
    { name: '.env.local', kind: 'file', text: 'SECRET=123' },
  ]);
  assert.deepEqual(chat.attachments.map((a) => a.name), ['extra.ts'], 'secret attachments are filtered out');
  await chat.ask('check attached file', false);
  assert.deepEqual(chat.messages.at(-2).files.map((f) => f.name), ['extra.ts']);
  assert.equal(chat.attachments.length, 0, 'attachments clear after send');

  await vscode.commands.executeCommand('eomara.app');
  const tabs = () => vscode.window.tabGroups.all.flatMap((g) => g.tabs).map((t) => t.label);
  for (let i = 0; i < 100 && !tabs().some((t) => /Eomara AI/.test(t)); i++) await new Promise((r) => setTimeout(r, 100));
  assert.ok(tabs().some((t) => /Eomara AI/.test(t)), 'the title of the app is on a tab: ' + tabs().join(' | '));
  const before = tabs().length;
  await vscode.commands.executeCommand('eomara.app');
  assert.equal(tabs().length, before, 'the same tab is used again');

  const secret = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, '.env');
  writeFileSync(secret.fsPath, 'A=1');
  await vscode.window.showTextDocument(secret);
  await chat.ask('hello', true);
  assert.deepEqual(chat.messages.at(-2).files, [], 'a file with secrets stays out');
  await vscode.workspace.getConfiguration('eomara').update('port', 9, vscode.ConfigurationTarget.Global);
  await vscode.commands.executeCommand('eomara.review');
  assert.match(said.at(-1), /engine does not answer/);
}
