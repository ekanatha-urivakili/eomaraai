// The chat in the side bar. It is a temporary chat: the engine keeps nothing of it.
import { randomBytes } from 'node:crypto';
import * as vscode from 'vscode';
import { Agent, type Mode } from './agent';
import { api, events, model } from './engine';
import type { Reviews } from './review';

interface Message { role: 'user' | 'assistant'; content: string; files?: { name: string; text: string }[] }
const MOST = 60_000;

export class Chat implements vscode.WebviewViewProvider {
  messages: Message[] = [];
  error = '';
  private view?: vscode.WebviewView;
  private stop?: AbortController;
  private waiting = '';
  readonly agent: Agent;
  constructor(reviews: Reviews) { this.agent = new Agent(reviews, () => this.show()); }

  resolveWebviewView(view: vscode.WebviewView) {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [] };
    view.webview.html = page(randomBytes(16).toString('base64url'));
    view.onDidDispose(() => { this.view = undefined; });
    view.webview.onDidReceiveMessage((m: { type: string; text?: string; context?: boolean; mode?: string }) => {
      if (m.type === 'ready') { this.show(); if (this.waiting) { this.post({ type: 'fill', text: this.waiting }); this.waiting = ''; } }
      if (m.type === 'send' && m.text?.trim()) void (m.mode && m.mode !== 'chat' ? this.task(m.text.trim(), m.mode as Mode) : this.ask(m.text.trim(), m.context !== false));
      if (m.type === 'stop') { this.stop?.abort(); void this.guard(() => this.agent.stop()); }
      if (m.type === 'new') { this.stop?.abort(); void this.guard(() => this.agent.stop()); this.agent.forget(); this.messages = []; this.show(); }
      if (m.type === 'approve' || m.type === 'reject') void this.guard(() => this.agent.decide(m.type === 'approve'));
      if (m.type === 'diff') void this.guard(() => this.agent.diff());
      if (m.type === 'model') void vscode.commands.executeCommand('eomara.model');
      if (m.type === 'mention') void this.guard(async () => { const f = await this.agent.pickFile(); if (f) this.post({ type: 'insert', text: `@${f} ` }); });
    });
  }
  /** Opens the view with a question that the person can still change. */
  async fill(text: string) {
    this.waiting = text;
    await vscode.commands.executeCommand('eomara.chat.focus');
    if (this.view?.visible) this.post({ type: 'fill', text });
  }
  private post(m: unknown) { void this.view?.webview.postMessage(m); }
  private async guard(run: () => Promise<unknown>) {
    try { await run(); } catch (err) { this.post({ type: 'error', text: this.error = err instanceof Error ? err.message : String(err) }); }
  }
  /** A task for the agent. The next one goes on from it until the person presses New. */
  async task(goal: string, mode: Mode) {
    if (this.stop || this.agent.busy) return;
    this.error = '';
    this.messages.push({ role: 'user', content: goal });
    await this.guard(async () => {
      const run = await this.agent.start(goal, mode);
      if (run) this.messages.push({ role: 'assistant', content: run.final_answer ?? `Stopped: ${run.halt_reason ?? 'no answer'}` });
      else this.messages.pop();
    });
    this.show();
    return this.agent.run;
  }
  private state() {
    const r = this.agent.run, p = r?.pending_approval;
    return { model: model() ?? 'Default model', plan: !this.agent.busy && r?.mode === 'plan' && r.state === 'done', steps: this.agent.busy ? r?.steps.map((s) => `${s.tool} ${String(s.args.path ?? s.args.program ?? s.args.query ?? s.args.pattern ?? '')}${['denied', 'rejected'].includes(s.decision) ? ' (refused)' : ''}`) ?? [] : [],
      wait: p && this.agent.busy ? { what: p.tool === 'run_command' ? `Run: ${[p.args.program, ...(Array.isArray(p.args.args) ? p.args.args : [])].join(' ')}${p.args.network ? ' (with the network)' : ''}` : p.args.path ? `Change ${String(p.args.path)}` : `${p.tool} ${JSON.stringify(p.args)}`, reason: p.reason, file: !!p.args.path } : null };
  }
  show() { this.post({ type: 'all', busy: !!this.stop || this.agent.busy, ...this.state(), messages: this.messages.map((m) => ({ role: m.role, content: m.content, files: m.files?.map((f) => f.name) })) }); }

  /** What the editor shows now: the selection or the whole file, and its problems. Files with secrets stay out. */
  private context(): { name: string; text: string }[] {
    const editor = vscode.window.activeTextEditor ?? vscode.window.visibleTextEditors.find((e) => e.document.uri.scheme === 'file');
    if (!editor || editor.document.uri.scheme !== 'file') return [];
    const name = vscode.workspace.asRelativePath(editor.document.uri);
    if (/(^|\/)(\.env(?!\.example$)[^/]*|id_[a-z0-9]+|[^/]*\.(pem|key|p12|pfx)|credentials[^/]*|secrets?\/.*)$/i.test(name)) return [];
    const some = !editor.selection.isEmpty;
    const text = editor.document.getText(some ? editor.selection : undefined).slice(0, MOST);
    const problems = vscode.languages.getDiagnostics(editor.document.uri).slice(0, 20).map((d) => `line ${d.range.start.line + 1}: ${d.message}`);
    return [{ name: some ? `${name}, lines ${editor.selection.start.line + 1} to ${editor.selection.end.line + 1}` : name, text: text + (problems.length ? `\n\nProblems that the editor shows:\n${problems.join('\n')}` : '') }];
  }

  async ask(text: string, withContext: boolean): Promise<string> {
    if (this.stop || this.agent.busy) return '';
    const stop = this.stop = new AbortController();
    this.messages.push({ role: 'user', content: text, files: withContext ? this.context() : [] });
    const answer: Message = { role: 'assistant', content: '' };
    this.show();
    this.error = '';
    let id = '';
    try {
      ({ id } = await api<{ id: string }>('/api/chat/generations', 'POST', { messages: this.messages, model: model() }));
      this.messages.push(answer);
      for await (const e of events(`/api/generations/${id}/events`, stop.signal)) {
        if (e.name === 'snapshot') answer.content = String(e.data.content ?? '');
        if (e.name === 'token') answer.content += String(e.data.delta ?? '');
        if (e.name === 'error') throw new Error(String(e.data.error ?? 'The model gave no answer.'));
        this.post({ type: 'part', content: answer.content });
        if (['done', 'cancelled'].includes(e.name)) break;
      }
    } catch (err) {
      if (stop.signal.aborted) { if (id) void api(`/api/generations/${id}/cancel`, 'POST', {}).catch(() => {}); }
      else this.post({ type: 'error', text: this.error = err instanceof Error ? err.message : String(err) });
      if (!answer.content) this.messages = this.messages.filter((m) => m !== answer);
    } finally {
      this.stop = undefined;
      this.show();
    }
    return answer.content;
  }
}

function page(nonce: string): string {
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'"><title>Chat</title>
<style nonce="${nonce}">
body{display:flex;flex-direction:column;height:100vh;margin:0;padding:0 12px 12px;box-sizing:border-box;color:var(--vscode-foreground);font:var(--vscode-font-size)/1.5 var(--vscode-font-family)}
#list{flex:1;overflow:auto;padding:8px 0}.m{white-space:pre-wrap;overflow-wrap:anywhere;margin:0 0 14px}.user{padding:8px 10px;border-radius:8px;background:var(--vscode-input-background)}
small,#hint{color:var(--vscode-descriptionForeground)}#error{color:var(--vscode-errorForeground)}pre{margin:6px 0;padding:8px;overflow:auto;border-radius:6px;background:var(--vscode-textCodeBlock-background);font-family:var(--vscode-editor-font-family);white-space:pre}
textarea{width:100%;box-sizing:border-box;resize:vertical;padding:8px;border:1px solid var(--vscode-input-border,transparent);border-radius:6px;background:var(--vscode-input-background);color:var(--vscode-input-foreground);font:inherit}
.row{display:flex;gap:8px;align-items:center;margin-top:8px}.row label{flex:1}button{padding:5px 12px;border:0;border-radius:4px;background:var(--vscode-button-background);color:var(--vscode-button-foreground);font:inherit;cursor:pointer}button.second{background:var(--vscode-button-secondaryBackground);color:var(--vscode-button-secondaryForeground)}
select,.link{max-width:50%;padding:4px;border:1px solid var(--vscode-dropdown-border,transparent);border-radius:4px;background:var(--vscode-dropdown-background);color:var(--vscode-dropdown-foreground);font:inherit}.link{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
#wait{padding:10px;margin:0 0 10px;border:1px solid var(--vscode-inputValidation-warningBorder);border-radius:6px;overflow-wrap:anywhere}#steps{margin:0 0 8px;padding-left:18px;color:var(--vscode-descriptionForeground);overflow-wrap:anywhere}[hidden]{display:none!important}
:focus-visible{outline:1px solid var(--vscode-focusBorder);outline-offset:1px}
</style></head><body><div id="list" role="log" aria-label="Chat"></div><p id="hint">Ask about the open file, or choose how the agent works and give it a task in this folder.</p><ol id="steps" aria-label="Steps" hidden></ol><div id="wait" role="alert" hidden><b id="what"></b><br><small id="why"></small><div class="row"><button id="yes">Approve</button><button id="no" class="second">Reject</button><button id="diff" class="second">Show the change</button></div></div><div class="row" id="plan" hidden><button id="carry">Carry out the plan</button><small>You approve each change.</small></div><p id="error" role="alert"></p>
<textarea id="text" rows="3" aria-label="Your question" placeholder="Ask about your code"></textarea>
<div class="row"><select id="mode" aria-label="What it does"><option value="chat">Chat</option><option value="ask">Agent, asks first</option><option value="edits">Agent, accepts edits</option><option value="plan">Agent, plans first</option></select><button id="model" class="link" title="Choose the model"></button><button id="at" class="second" title="Name a file" aria-label="Name a file">@</button></div>
<div class="row"><label id="with"><input id="context" type="checkbox" checked> Send the open file along</label><button id="new" class="second">New</button><button id="send">Send</button></div>
<script nonce="${nonce}">
const vscode=acquireVsCodeApi(),$=(id)=>document.getElementById(id);let busy=false;
// Text goes in as text only. Parts between three backticks become code.
const fill=(at,content)=>{at.replaceChildren();content.split(/^\`\`\`.*$/m).forEach((part,i)=>{const e=document.createElement(i%2?'pre':'span');e.textContent=i%2?part.replace(/^\\n/,''):part;at.append(e)})};
const add=(m)=>{const e=document.createElement('div');e.className='m '+m.role;fill(e,m.content);if(m.files&&m.files.length){const s=document.createElement('small');s.textContent='\\nWith '+m.files.join(', ');e.append(s)}$('list').append(e);return e};
const down=()=>{$('list').scrollTop=1e9};
addEventListener('message',({data:m})=>{
 if(m.type==='all'){busy=m.busy;$('list').replaceChildren();m.messages.forEach(add);$('hint').hidden=m.messages.length>0;$('send').textContent=busy?'Stop':'Send';$('model').textContent=m.model;$('plan').hidden=!m.plan;$('steps').hidden=!m.steps.length;$('steps').replaceChildren(...m.steps.map((s)=>{const e=document.createElement('li');e.textContent=s;return e}));$('wait').hidden=!m.wait;if(m.wait){$('what').textContent=m.wait.what;$('why').textContent=m.wait.reason;$('diff').hidden=!m.wait.file}down()}
 if(m.type==='part'){const l=$('list');let e=l.lastElementChild;if(!e||!e.classList.contains('assistant'))e=add({role:'assistant',content:''});fill(e,m.content);down()}
 if(m.type==='error')$('error').textContent=m.text;
 if(m.type==='insert'){const t=$('text');t.setRangeText(m.text,t.selectionStart,t.selectionEnd,'end');t.focus()}
 if(m.type==='fill'){$('text').value=m.text;$('text').focus()}
});
const go=()=>{if(busy)return vscode.postMessage({type:'stop'});const text=$('text').value;if(!text.trim())return;$('error').textContent='';$('text').value='';vscode.postMessage({type:'send',text,mode:$('mode').value,context:$('context').checked})};
const mode=()=>{$('with').style.visibility=$('mode').value==='chat'?'':'hidden';$('text').placeholder=$('mode').value==='chat'?'Ask about your code':'Describe the task'};$('mode').onchange=mode;
for(const [id,type] of [['yes','approve'],['no','reject'],['diff','diff'],['model','model'],['at','mention']])$(id).onclick=()=>vscode.postMessage({type});
$('carry').onclick=()=>{$('mode').value='ask';mode();vscode.postMessage({type:'send',text:'Carry out the plan.',mode:'ask'})};
$('send').onclick=go;$('new').onclick=()=>vscode.postMessage({type:'new'});
$('text').onkeydown=(e)=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(!busy)go()}};
vscode.postMessage({type:'ready'});
</script></body></html>`;
}
