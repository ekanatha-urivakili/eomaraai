// The chat in the side bar. It is a temporary chat: the engine keeps nothing of it.
import { randomBytes } from 'node:crypto';
import * as vscode from 'vscode';
import { api, events, model } from './engine';

interface Message { role: 'user' | 'assistant'; content: string; files?: { name: string; text: string }[] }
const MOST = 60_000;

export class Chat implements vscode.WebviewViewProvider {
  messages: Message[] = [];
  error = '';
  private view?: vscode.WebviewView;
  private stop?: AbortController;
  private waiting = '';

  resolveWebviewView(view: vscode.WebviewView) {
    this.view = view;
    view.webview.options = { enableScripts: true, localResourceRoots: [] };
    view.webview.html = page(randomBytes(16).toString('base64url'));
    view.onDidDispose(() => { this.view = undefined; });
    view.webview.onDidReceiveMessage((m: { type: string; text?: string; context?: boolean }) => {
      if (m.type === 'ready') { this.show(); if (this.waiting) { this.post({ type: 'fill', text: this.waiting }); this.waiting = ''; } }
      if (m.type === 'send' && m.text?.trim()) void this.ask(m.text.trim(), m.context !== false);
      if (m.type === 'stop') this.stop?.abort();
      if (m.type === 'new') { this.stop?.abort(); this.messages = []; this.show(); }
    });
  }
  /** Opens the view with a question that the person can still change. */
  async fill(text: string) {
    this.waiting = text;
    await vscode.commands.executeCommand('eminent.chat.focus');
    if (this.view?.visible) this.post({ type: 'fill', text });
  }
  private post(m: unknown) { void this.view?.webview.postMessage(m); }
  private show() { this.post({ type: 'all', busy: !!this.stop, messages: this.messages.map((m) => ({ role: m.role, content: m.content, files: m.files?.map((f) => f.name) })) }); }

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
    if (this.stop) return '';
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
:focus-visible{outline:1px solid var(--vscode-focusBorder);outline-offset:1px}
</style></head><body><div id="list" role="log" aria-label="Chat"></div><p id="hint">Ask about the open file. The answer comes from the engine on this computer.</p><p id="error" role="alert"></p>
<textarea id="text" rows="3" aria-label="Your question" placeholder="Ask about your code"></textarea>
<div class="row"><label><input id="context" type="checkbox" checked> Send the open file along</label><button id="new" class="second">New</button><button id="send">Send</button></div>
<script nonce="${nonce}">
const vscode=acquireVsCodeApi(),$=(id)=>document.getElementById(id);let busy=false;
// Text goes in as text only. Parts between three backticks become code.
const fill=(at,content)=>{at.replaceChildren();content.split(/^\`\`\`.*$/m).forEach((part,i)=>{const e=document.createElement(i%2?'pre':'span');e.textContent=i%2?part.replace(/^\\n/,''):part;at.append(e)})};
const add=(m)=>{const e=document.createElement('div');e.className='m '+m.role;fill(e,m.content);if(m.files&&m.files.length){const s=document.createElement('small');s.textContent='\\nWith '+m.files.join(', ');e.append(s)}$('list').append(e);return e};
const down=()=>{$('list').scrollTop=1e9};
addEventListener('message',({data:m})=>{
 if(m.type==='all'){busy=m.busy;$('list').replaceChildren();m.messages.forEach(add);$('hint').hidden=m.messages.length>0;$('send').textContent=busy?'Stop':'Send';down()}
 if(m.type==='part'){const l=$('list');let e=l.lastElementChild;if(!e||!e.classList.contains('assistant'))e=add({role:'assistant',content:''});fill(e,m.content);down()}
 if(m.type==='error')$('error').textContent=m.text;
 if(m.type==='fill'){$('text').value=m.text;$('text').focus()}
});
const go=()=>{if(busy)return vscode.postMessage({type:'stop'});const text=$('text').value;if(!text.trim())return;$('error').textContent='';$('text').value='';vscode.postMessage({type:'send',text,context:$('context').checked})};
$('send').onclick=go;$('new').onclick=()=>vscode.postMessage({type:'new'});
$('text').onkeydown=(e)=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(!busy)go()}};
vscode.postMessage({type:'ready'});
</script></body></html>`;
}
