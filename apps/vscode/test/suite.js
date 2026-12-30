// Runs inside a real VS Code, against the real engine with a fake model.
const assert = require('node:assert/strict');
const { existsSync, readFileSync, writeFileSync } = require('node:fs');
const { Script } = require('node:vm');
const vscode = require('vscode');
const { page } = require('../out/page.js');

exports.run = async () => {
  let result = 'ok';
  try { await all(); } catch (err) { result = String(err?.stack ?? err); }
  writeFileSync(process.env.EOMARA_TEST_RESULT, result);
};
async function all() {
  const said = [];
  vscode.window.showInformationMessage = async (text, options) => { said.push(text); return options?.modal ? (/change/.test(text) ? 'Allow Changes' : 'Allow Reading') : undefined; };
  vscode.window.showErrorMessage = async (text) => { said.push('ERROR ' + text); };
  const { reviews, chat, teams } = await vscode.extensions.getExtension('eomara.eomara').activate();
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
  // Not with the command `undo`: that goes to whatever has the focus, and the chat takes it a moment after `followUp`.
  await editor.edit((e) => e.delete(new vscode.Range(0, 0, 0, 1)));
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

  // The agent asks, a no says what to do instead, and the engine's own record is below the answer. All of it through the messages of the page.
  const own_ = chat.view, sent = [];
  let press_;
  const fake_ = { webview: { postMessage: async (m) => { sent.push(m); }, onDidReceiveMessage: (f) => { press_ = f; } }, onDidDispose: () => {} };
  chat.resolveWebviewView(fake_);
  const now = () => sent.findLast((m) => m.type === 'all');
  const waits = async (what, ok) => { await until(() => now()?.wait && ok(now().wait), what); return now().wait; };
  const greet = async (answer, first) => {
    chat.agent.forget();
    const task = chat.task('Write a greeting in the right language', 'ask');
    const q = await waits('the agent asks a question', (w) => w.question);
    assert.deepEqual([q.question, q.options], ['Which language should it be?', ['English', 'Telugu']]);
    assert.equal(fake_.badge.value, 1, 'a hidden side bar says that somebody is needed');
    await first?.(q);
    press_({ ...answer, step: q.step });
    press_({ ...answer, step: q.step }); // pressed twice
    return { task, action: await waits('the change waits', (w) => !w.question && /wrong\.txt/.test(w.what)) };
  };
  const { task: greeting, action } = await greet({ type: 'approve', text: ' Telugu ' }, async (q) => {
    press_({ type: 'approve', text: 'take sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789', step: q.step });
    await until(() => /seems to contain/.test(chat.error), 'words with a key are not sent');
    chat.show();
    assert.equal(now().wait.step, q.step, 'the question is still open');
  });
  assert.equal(chat.error, '', 'the problem is gone after a good answer');
  assert.match(chat.agent.run.pending_approval.args.content, /Hello in Telugu/, 'the agent got the words');
  press_({ type: 'reject', text: 'Name it greeting.txt', step: action.step });
  const second = await waits('the corrected change waits', (w) => /greeting\.txt/.test(w.what));
  press_({ type: 'approve', step: action.step }); // a click on what is gone
  await new Promise((r) => setTimeout(r, 300));
  assert.equal(chat.agent.run.pending_approval?.step_id, second.step, 'it does not count for the next one');
  press_({ type: 'approve', step: second.step });
  const greeted = await greeting;
  assert.equal(greeted.state, 'done', chat.error);
  assert.match(JSON.stringify(greeted.steps), /Name it greeting\.txt/, 'the agent read the reason');
  assert.equal(chat.messages.at(-1).record, 'Changed greeting.txt. You refused one action.');
  assert.equal(now().messages.at(-1).record, chat.messages.at(-1).record);
  assert.equal(fake_.badge, undefined);
  // Left to the agent, it goes on. A task that is stopped has a record too.
  const { task: left } = await greet({ type: 'reject', text: '' });
  assert.equal(chat.agent.run.steps.find((s) => s.tool === 'ask_person').decision, 'rejected');
  await chat.agent.stop();
  assert.equal((await left).state, 'halted');
  assert.equal(chat.messages.at(-1).record, 'Changed no file. The plan has 2 steps open.');
  chat.view = own_;

  // Hold the launch response until New Chat starts another task. The old run must be cancelled on arrival.
  chat.agent.forget();
  const fetch = global.fetch;
  let release, launched;
  const held = new Promise((resolve) => { release = resolve; });
  const started = new Promise((resolve) => { launched = resolve; });
  global.fetch = async (url, init) => {
    const response = await fetch(url, init);
    if (String(url).endsWith('/api/agent/runs') && init?.method === 'POST'
        && JSON.parse(init.body).goal === 'write abandoned.txt: x') {
      launched((await response.clone().json()).id);
      await held;
    }
    return response;
  };
  try {
    const old = chat.task('write abandoned.txt: x', 'ask');
    const id = await started;
    chat.newChat();
    const next = chat.task('write kept.txt: x', 'ask');
    await until(() => chat.agent.run?.pending_approval, 'the new task asks');
    const keep = chat.agent.run.id;
    release();
    assert.equal(await old, undefined);
    assert.equal(chat.agent.run?.id, keep);
    const { api } = require('../out/engine.js');
    const run = await api(`/api/agent/runs/${id}`);
    assert.equal(run.state, 'halted');
    await chat.agent.decide(true);
    assert.equal((await next).state, 'done');
    assert.equal(existsSync(made.replace('made', 'abandoned')), false);
  } finally {
    release();
    global.fetch = fetch;
  }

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

  // Effort: the levels come from the engine, the choice goes along with a question and a task, and a large task is planned and checked.
  const fake = () => chat.catalog.installed.find((m) => m.name === 'fake:1b');
  assert.deepEqual(fake().efforts, ['low', 'medium', 'high']);
  await chat.setEffort('high');
  await chat.ask('hello', false);
  assert.equal(chat.messages.at(-1).thinking, 'Let me think.', 'High lets the model think');
  await chat.setEffort('low');
  await chat.ask('hello', false);
  assert.equal(chat.messages.at(-1).thinking, '', 'Low does not');
  chat.agent.forget();
  const large = await chat.task('write large.txt: x', 'auto', true);
  assert.equal(large.state, 'done', chat.error);
  assert.deepEqual([large.workflow, large.effort], [true, 'low']);
  assert.deepEqual(large.steps.filter((s) => /^workflow_/.test(s.tool)).map((s) => s.tool), ['workflow_plan', 'workflow_check']);
  chat.agent.forget();
  await chat.setEffort('');

  // Knowledge: an answer from a collection has its sources and says what is not in them, and a collection that is gone is let go.
  const { api } = require('../out/engine.js');
  const { knowledge: made_k } = await api('/api/knowledge', 'POST', { name: 'Handbook' });
  await api(`/api/knowledge/${made_k.id}/sources`, 'POST', { name: 'refunds.md', text: 'Refunds are paid within 14 days.' });
  assert.deepEqual((await chat.refreshKnowledge()).map((k) => k.name), ['Handbook']);
  for (let i = 0; i < 50 && (await api(`/api/knowledge/${made_k.id}`)).knowledge.job; i++) await new Promise((r) => setTimeout(r, 100));
  chat.knowledge = made_k.id;
  assert.match(await chat.ask('When are refunds paid?', false), /14 days \[1\]/, chat.error);
  const { sources } = chat.messages.at(-1);
  assert.deepEqual([sources.name, sources.passages[0].name], ['Handbook', 'refunds.md']);
  assert.match(sources.check.open[0].text, /99 euros/);
  await api(`/api/knowledge/${made_k.id}`, 'DELETE');
  await chat.refreshKnowledge();
  assert.equal(chat.knowledge, '');

  // Deleting a message: only that one goes, a reply that is still written stops, and the agent does not go on from a deleted task.
  const middle = chat.messages.at(-2), rest = chat.messages.filter((m) => m !== middle);
  await chat.remove(middle.id);
  assert.deepEqual(chat.messages, rest, 'only that message goes');
  const slow = chat.ask('a slow one', false);
  await until(() => chat.messages.at(-1).role === 'assistant' && chat.messages.at(-1).content, 'the reply begins');
  await chat.remove(chat.messages.at(-1).id);
  await slow;
  assert.equal(chat.messages.at(-1).content, 'a slow one', 'the reply is gone and does not come back');
  await chat.remove(chat.messages.at(-1).id);
  assert.deepEqual(chat.messages, rest);
  assert.equal(chat.error, '');
  chat.agent.forget();
  await chat.task('write gone.txt: x', 'edits');
  assert.equal(chat.messages.at(-1).run, chat.agent.run.id);
  await chat.remove(chat.messages.at(-1).id);
  assert.equal(chat.agent.run, undefined, 'the next task begins anew');

  // The page: its script is valid, and nothing in it needs more than the policy allows.
  const html = page('n');
  assert.match(page('n', 'data:image/png;base64,AA=='), /<img src="data:image\/png;base64,AA==" alt=""><span>Eomara AI<\/span>/);
  new Script(html.match(/<script nonce="n">([^]*?)<\/script>/)[1]);
  assert.doesNotMatch(html, / on[a-z]+=| style="|https?:\/\/(?!www\.w3\.org)/);
  assert.doesNotMatch(html, /\$\('ic\w+'\)\.hidden/, 'an SVG has no property “hidden”, so the stop button kept its arrow');
  for (const id of ['own', 'answer', 'leave', 'instead']) assert.match(html, new RegExp(`id="${id}"`));
  for (const id of ['add', 'mode', 'model', 'effort', 'more']) assert.match(html, new RegExp(`<button id="${id}"[^>]*aria-haspopup="menu"`));

  // Memory and documents: a fact reaches a later question, and a long answer opens as Markdown or becomes a PDF.
  assert.match(await chat.ask('/remember I work with Rust', false), /remember/);
  assert.match(await chat.ask('what do you know about my work with Rust?', false), /I work with Rust/);
  const doc = await chat.ask('/design-doc a small shop', false);
  assert.match(doc, /^# Shop platform[^]*autonumber[^]*Phase 2: Launch/, chat.error);
  const target = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, 'shop.pdf');
  vscode.window.showSaveDialog = async () => target;
  await chat.savePdf(chat.messages.at(-1).id);
  assert.equal(readFileSync(target.fsPath).subarray(0, 5).toString(), '%PDF-');
  await chat.openDocument(chat.messages.at(-1).id);
  assert.ok(vscode.workspace.textDocuments.some((d) => d.isUntitled && d.languageId === 'markdown' && d.getText() === doc), 'the document is open');

  // A team: the plan waits for a yes, a question is answered in the editor, each file is seen before and after, and the result is taken.
  const own = { info: vscode.window.showInformationMessage, warn: vscode.window.showWarningMessage, input: vscode.window.showInputBox, pick: vscode.window.showQuickPick };
  const press = [], shown = [];
  vscode.window.showInputBox = async () => 'write team.txt: by a team';
  vscode.window.showQuickPick = async (l) => (await l)[0];
  const answer_ = async (text, ...rest) => { shown.push(text + ' ' + (rest[0]?.detail ?? '')); const buttons = rest.filter((x) => typeof x === 'string'); return buttons.find((b) => press.includes(b)); };
  vscode.window.showInformationMessage = answer_; vscode.window.showWarningMessage = answer_;
  const teamFile = made.replace('made', 'team');
  await vscode.commands.executeCommand('eomara.team');
  assert.equal(teams.team?.state, 'ready', 'nothing starts without a yes: ' + shown.join(' | '));
  assert.ok(shown.some((s) => /^Start \d tasks?\? /.test(s)), shown.join(' | '));
  assert.ok(teams.getChildren().length, 'the tasks are in the list');
  await api(`/api/teams/${teams.team.id}`, 'PATCH', { options: { mode: 'ask', second: false } });
  await teams.refresh();
  press.push('Start', 'Allow Once', 'Take It');
  await vscode.commands.executeCommand('eomara.teamPause');
  for (let i = 0; i < 150 && !teams.result; i++) {
    const c = teams.team.cards.find((x) => x.column === 'needs');
    if (c) { assert.match(teams.getTreeItem({ card: c }).label, /^\d /); await vscode.commands.executeCommand('eomara.teamCard', c.n); }
    await new Promise((r) => setTimeout(r, 150));
    await teams.refresh();
  }
  assert.equal(teams.team.state, 'finished', JSON.stringify(teams.team.cards.map((c) => [c.state, c.why])) + said.at(-1));
  assert.ok(vscode.workspace.textDocuments.some((d) => d.uri.scheme === 'eomara-team' && d.languageId === 'diff' && /\+by a team/.test(d.getText())), 'the question was shown as a difference');
  assert.equal(existsSync(teamFile), false, 'the folder stays as it is');
  // The person writes in a file of the folder while the change is open. Nothing is taken before they said what happens to it.
  const mine_ = vscode.Uri.file(made.replace('made', 'mine'));
  writeFileSync(mine_.fsPath, 'mine\n');
  const open_ = await vscode.workspace.openTextDocument(mine_);
  vscode.window.showInformationMessage = async (text, ...rest) => {
    if (/^Take the result/.test(text) && !open_.isDirty) {
      const edit = new vscode.WorkspaceEdit();
      edit.insert(mine_, new vscode.Position(0, 0), 'not saved, ');
      await vscode.workspace.applyEdit(edit);
    }
    return answer_(text, ...rest);
  };
  await vscode.commands.executeCommand('eomara.teamTake');
  assert.match(shown.at(-1), /^Some files are not saved\. .*mine\.txt/);
  assert.equal(existsSync(teamFile), false, 'nothing is taken without an answer');
  assert.equal(open_.isDirty, true);
  press.push('Save and Take');
  await vscode.commands.executeCommand('eomara.teamTake');
  assert.equal(readFileSync(mine_.fsPath, 'utf8'), 'not saved, mine\n');
  assert.match(readFileSync(teamFile, 'utf8'), /by a team/, said.at(-1));
  assert.equal(teams.team.state, 'taken');
  Object.assign(vscode.window, { showInformationMessage: own.info, showWarningMessage: own.warn, showInputBox: own.input, showQuickPick: own.pick });

  await vscode.commands.executeCommand('eomara.app');
  const tabs = () => vscode.window.tabGroups.all.flatMap((g) => g.tabs).map((t) => t.label);
  for (let i = 0; i < 100 && !tabs().some((t) => /Eomara AI/.test(t)); i++) await new Promise((r) => setTimeout(r, 100));
  assert.ok(tabs().some((t) => /Eomara AI/.test(t)), 'the title of the app is on a tab: ' + tabs().join(' | '));
  const before = tabs().length;
  await vscode.commands.executeCommand('eomara.app');
  assert.equal(tabs().length, before, 'the same tab is used again');

  // Updates come from the app on this computer, not from a marketplace.
  const { editorOf, older, offer } = require('../out/update.js');
  assert.equal(editorOf('Visual Studio Code'), 'vscode');
  assert.equal(editorOf('Visual Studio Code - Insiders'), 'insiders');
  assert.equal(editorOf('Cursor'), 'cursor');
  assert.equal(older('1.2.0', '1.10.0'), true);
  assert.equal(older('1.2.0', '1.2.0'), false);
  assert.equal(older('1.3.0', '1.2.9'), false);
  assert.equal(older('1.2.0', 'nightly'), false);
  const mine = vscode.extensions.getExtension('eomara.eomara').packageJSON.version;
  assert.equal(await offer(mine, 'vscode'), undefined, 'the same version offers nothing');
  const engine = await offer('0.0.1', 'vscode');
  assert.equal(engine, mine, 'the engine has the version of the extension that came with it');
  assert.match(said.at(-1), new RegExp(`Eomara AI ${mine} is on this computer, and this extension is version 0.0.1`));

  const secret = vscode.Uri.joinPath(vscode.workspace.workspaceFolders[0].uri, '.env');
  writeFileSync(secret.fsPath, 'A=1');
  await vscode.window.showTextDocument(secret);
  await chat.ask('hello', true);
  assert.deepEqual(chat.messages.at(-2).files, [], 'a file with secrets stays out');
  await vscode.workspace.getConfiguration('eomara').update('port', 9, vscode.ConfigurationTarget.Global);
  await vscode.commands.executeCommand('eomara.review');
  assert.match(said.at(-1), /engine does not answer/);
}
