// The page of the side bar. It only shows what `chat.ts` sends and says what the person chose. No import, so that it can also be opened without VS Code.
export function page(nonce: string): string {
  return `<!DOCTYPE html><html lang="en"><head><meta charset="utf-8"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'nonce-${nonce}'; script-src 'nonce-${nonce}'; img-src data:;"><title>Eomara AI</title>
<style nonce="${nonce}">
*{box-sizing:border-box}
@supports selector(::-webkit-scrollbar){::-webkit-scrollbar{width:8px;height:8px}::-webkit-scrollbar-button{display:none;width:0;height:0}::-webkit-scrollbar-track,::-webkit-scrollbar-corner{background:transparent}::-webkit-scrollbar-thumb{border:2px solid transparent;border-radius:999px;background:color-mix(in srgb,var(--vscode-foreground,#888) 22%,transparent);background-clip:padding-box}::-webkit-scrollbar-thumb:hover{background:color-mix(in srgb,var(--vscode-foreground,#888) 40%,transparent);background-clip:padding-box}::-webkit-scrollbar-thumb:active{background:color-mix(in srgb,var(--vscode-foreground,#888) 55%,transparent);background-clip:padding-box}}
@supports not selector(::-webkit-scrollbar){*{scrollbar-width:thin;scrollbar-color:color-mix(in srgb,var(--vscode-foreground,#888) 22%,transparent) transparent}}
body{display:flex;flex-direction:column;height:100vh;margin:0;padding:0;color:var(--vscode-foreground);background:var(--vscode-sideBar-background);font:var(--vscode-font-size)/1.5 var(--vscode-font-family)}
.topbar{display:flex;align-items:center;gap:6px;padding:8px 10px;border-bottom:1px solid var(--vscode-panel-border,var(--vscode-widget-border,rgba(128,128,128,.2)));flex:none}
.topbar-title{font-weight:600;font-size:12px;letter-spacing:.02em;display:flex;align-items:center;gap:6px;flex:1;min-width:0}
.dot{width:7px;height:7px;border-radius:50%;background:var(--vscode-testing-iconPassed,#22c55e);flex:none}
.icon-btn{display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;padding:0;border:0;border-radius:6px;background:transparent;color:var(--vscode-foreground);cursor:pointer;opacity:.82}
.icon-btn:hover{background:var(--vscode-toolbar-hoverBackground,rgba(128,128,128,.16));opacity:1}
.icon-btn[aria-expanded="true"]{background:var(--vscode-toolbar-hoverBackground,rgba(128,128,128,.16));opacity:1}
.icon-btn:disabled{opacity:.4;cursor:default}
svg{flex:none;width:16px;height:16px;fill:none;stroke:currentColor;stroke-width:1.5;stroke-linecap:round;stroke-linejoin:round}
svg.sm{width:12px;height:12px;stroke-width:2}
.acts{display:flex;gap:2px;margin:4px 0 -2px -5px}
.acts .icon-btn{width:24px;height:24px;color:var(--vscode-descriptionForeground)}
.acts .icon-btn:hover{color:var(--vscode-foreground)}
.acts .del:hover{color:var(--vscode-errorForeground)}
.acts svg{width:14px;height:14px}
#list{flex:1;overflow:auto;padding:10px;display:flex;flex-direction:column;gap:10px}
#list:empty{display:none}
.empty{margin:auto 0;padding:18px 12px;text-align:center;color:var(--vscode-descriptionForeground)}
.empty h3{margin:0 0 6px;font-size:14px;color:var(--vscode-foreground)}
.empty p{margin:0 0 12px;font-size:12px;line-height:1.45}
.quick{display:flex;flex-wrap:wrap;gap:6px;justify-content:center}
.chip-btn{padding:5px 10px;border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));border-radius:999px;background:var(--vscode-editor-background);color:var(--vscode-foreground);font-size:11px;cursor:pointer}
.chip-btn:hover{border-color:var(--vscode-focusBorder)}
.m{white-space:pre-wrap;overflow-wrap:anywhere;font-size:12.5px}
.m.user{padding:8px 10px;border-radius:10px;background:var(--vscode-input-background);border:1px solid var(--vscode-input-border,rgba(128,128,128,.2))}
.m.assistant{padding:4px 2px}
.m-meta{display:flex;flex-wrap:wrap;gap:4px;margin-top:6px}
.tag{display:inline-flex;align-items:center;gap:4px;padding:1px 7px;border-radius:999px;font-size:10.5px;background:var(--vscode-badge-background);color:var(--vscode-badge-foreground)}
.tag.mode{font-weight:600}
.src{margin-top:8px;font-size:11.5px}.src summary{cursor:pointer;color:var(--vscode-descriptionForeground)}.src div{margin:6px 0 0 4px;padding-left:8px;border-left:2px solid var(--vscode-textBlockQuote-border,rgba(128,128,128,.4));white-space:pre-wrap;overflow-wrap:anywhere}
.src b{display:block;font-weight:600}.warn{margin-top:8px;font-size:11.5px;color:var(--vscode-editorWarning-foreground,inherit);overflow-wrap:anywhere}
details.think{margin:0 0 6px;padding:6px 8px;border-radius:6px;background:var(--vscode-textBlockQuote-background,rgba(128,128,128,.1));font-size:11.5px;color:var(--vscode-descriptionForeground)}
details.think summary{cursor:pointer;font-weight:600;user-select:none}
.code-wrap{position:relative;margin:6px 0}
pre{margin:0;padding:8px 10px;overflow:auto;border-radius:6px;background:var(--vscode-textCodeBlock-background);font-family:var(--vscode-editor-font-family);font-size:11.5px;white-space:pre}
.copy-btn{position:absolute;top:4px;right:4px;padding:2px 6px;border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));border-radius:4px;background:var(--vscode-editor-background);color:var(--vscode-foreground);font-size:10px;cursor:pointer;opacity:.8}
.copy-btn:hover{opacity:1}
code.inline{padding:1px 4px;border-radius:4px;background:var(--vscode-textCodeBlock-background);font-family:var(--vscode-editor-font-family);font-size:11.5px}
#steps{margin:0 10px 6px;padding:6px 10px 6px 24px;border-radius:8px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.2));font-size:11.5px;color:var(--vscode-descriptionForeground);max-height:110px;overflow:auto}
#wait,#ask{margin:0 10px 8px;padding:10px;border:1px solid var(--vscode-inputValidation-warningBorder);border-radius:8px;background:var(--vscode-editor-background);font-size:12px}
#wait,#ask{overflow-wrap:anywhere}
#wait .row,#ask .row,#plan{display:flex;flex-wrap:wrap;gap:6px;align-items:center;margin-top:8px}
#ask p{margin:4px 0 0;white-space:pre-wrap}
#ask small{color:var(--vscode-descriptionForeground)}
#options:empty{display:none!important}
#options .btn-sec{max-width:100%;text-align:left}
#wait .btn-sec,#ask .btn-sec{border:1px solid var(--vscode-button-border,var(--vscode-widget-border,rgba(128,128,128,.35)))} /* some themes give them no colour of their own */
.line{flex:1 1 120px;min-width:0;padding:4px 8px;border:1px solid var(--vscode-input-border,rgba(128,128,128,.3));border-radius:6px;background:var(--vscode-input-background);color:var(--vscode-input-foreground);font:inherit;font-size:12px}
.line::placeholder{color:var(--vscode-input-placeholderForeground,var(--vscode-descriptionForeground))}
.btn-primary:disabled{opacity:.45;cursor:default}
.rec{margin-top:8px;font-size:11.5px;color:var(--vscode-descriptionForeground);overflow-wrap:anywhere}
#plan{margin:0 10px 8px;padding:8px 10px;border-radius:8px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.2))}
#error{margin:0 10px 6px;color:var(--vscode-errorForeground);font-size:11.5px}
#error:empty{display:none}
.composer-wrap{position:relative;padding:6px 10px 10px;flex:none}
.composer{border:1px solid var(--vscode-input-border,rgba(128,128,128,.3));border-radius:8px;background:var(--vscode-input-background);box-shadow:0 1px 2px rgba(0,0,0,.1);transition:border-color .15s}
.composer:focus-within{border-color:var(--vscode-focusBorder)}
.composer.drag{border-color:var(--vscode-focusBorder);outline:2px dashed var(--vscode-focusBorder);outline-offset:-3px}
.att-bar{display:flex;flex-wrap:wrap;gap:5px;padding:8px 10px 0;align-items:center}
.att-bar:empty{display:none}
.att-chip{display:inline-flex;align-items:center;gap:5px;padding:2px 6px;border-radius:6px;background:var(--vscode-editor-background);border:1px solid var(--vscode-widget-border,rgba(128,128,128,.25));font-size:11px;max-width:160px}
.att-chip img{width:18px;height:18px;object-fit:cover;border-radius:3px}
.att-chip span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.att-chip button{border:0;background:none;color:var(--vscode-descriptionForeground);cursor:pointer;padding:0 2px;font-size:12px;line-height:1}
.att-chip button:hover{color:var(--vscode-foreground)}
textarea{display:block;width:100%;resize:none;min-height:56px;max-height:200px;padding:9px 11px;border:0;outline:0;background:transparent;color:var(--vscode-input-foreground);font:inherit;font-size:13px;line-height:1.45}
textarea::placeholder{color:var(--vscode-input-placeholderForeground,var(--vscode-descriptionForeground))}
.bar{display:flex;align-items:center;gap:2px;min-width:0;padding:5px;border-top:1px solid var(--vscode-widget-border,rgba(128,128,128,.18))}
.bar .icon-btn{flex:none;color:var(--vscode-descriptionForeground);opacity:1}
.bar .icon-btn:hover:not(:disabled),.bar .icon-btn[aria-expanded="true"]{color:var(--vscode-foreground)}
.dd{display:inline-flex;align-items:center;gap:4px;min-width:0;height:26px;padding:0 6px;border:0;border-radius:6px;background:transparent;color:var(--vscode-descriptionForeground);font:inherit;font-size:11.5px;cursor:pointer}
.dd span{min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.dd:hover,.dd[aria-expanded="true"]{background:var(--vscode-toolbar-hoverBackground,rgba(128,128,128,.16));color:var(--vscode-foreground)}
.dd[aria-expanded="true"] svg.sm{transform:rotate(180deg)}
#mode,#effort{flex:none}
#model{flex:0 1 auto}
.menu{position:absolute;z-index:20;left:10px;bottom:calc(100% - 2px);width:min(320px,calc(100% - 20px));max-height:min(60vh,360px);overflow:auto;padding:4px;border:1px solid var(--vscode-menu-border,var(--vscode-widget-border,rgba(128,128,128,.3)));border-radius:8px;background:var(--vscode-menu-background,var(--vscode-editor-background));color:var(--vscode-menu-foreground,var(--vscode-foreground));box-shadow:0 4px 16px var(--vscode-widget-shadow,rgba(0,0,0,.3))}
.menu.below{top:40px;bottom:auto;left:auto;right:10px;width:min(240px,calc(100% - 20px))}
.menu h4{margin:0;padding:6px 8px 3px;font-size:11px;font-weight:500;color:var(--vscode-descriptionForeground)}
.menu hr{margin:4px 0;border:0;border-top:1px solid var(--vscode-menu-separatorBackground,rgba(128,128,128,.25))}
.menu button{display:flex;align-items:center;gap:8px;width:100%;min-height:28px;padding:4px 8px;border:0;border-radius:5px;background:transparent;color:inherit;font:inherit;font-size:12.5px;text-align:left;cursor:pointer}
.menu button:hover,.menu button:focus{outline:0;background:var(--vscode-menu-selectionBackground,var(--vscode-list-hoverBackground));color:var(--vscode-menu-selectionForeground,inherit)}
.menu .txt{flex:1;min-width:0;overflow-wrap:anywhere}
.menu small{display:block;font-size:11px;opacity:.75}
.menu .tick{visibility:hidden}
.menu [aria-checked="true"] .tick{visibility:visible}
.grow{flex:1}
.btn-primary{padding:4px 10px;border:0;border-radius:6px;background:var(--vscode-button-background);color:var(--vscode-button-foreground);font-size:11.5px;cursor:pointer}
.btn-sec{padding:4px 10px;border:0;border-radius:6px;background:var(--vscode-button-secondaryBackground);color:var(--vscode-button-secondaryForeground);font-size:11.5px;cursor:pointer}
.send-btn{display:inline-flex;align-items:center;justify-content:center;width:26px;height:26px;margin-left:2px;padding:0;border:0;border-radius:6px;background:var(--vscode-button-background);color:var(--vscode-button-foreground);cursor:pointer;flex:none}
.send-btn:hover:not(:disabled){background:var(--vscode-button-hoverBackground)}
.send-btn:disabled{opacity:.4;cursor:default}
.send-btn svg{width:15px;height:15px;stroke-width:2}
#mic .stop,#mic .wait{display:none}
#mic.recording{color:var(--vscode-errorForeground,#f14c4c);background:color-mix(in srgb,var(--vscode-errorForeground,#f14c4c) 16%,transparent)}
#mic.recording .rest,#mic.working .rest{display:none}
#mic.recording .stop{display:block;animation:pulse 1.4s ease-in-out infinite}
#mic.working .wait{display:block;animation:spin .9s linear infinite}
@keyframes pulse{50%{opacity:.45}}
@keyframes spin{to{transform:rotate(360deg)}}
@media (prefers-reduced-motion:reduce){#mic svg{animation:none!important}}
.mic-time{padding:0 2px 0 4px;font-size:11px;font-variant-numeric:tabular-nums;color:var(--vscode-errorForeground)}
[hidden]{display:none!important}
:focus-visible{outline:1px solid var(--vscode-focusBorder);outline-offset:1px}
textarea:focus-visible{outline:0} /* the frame around it shows the focus */
</style></head><body>
<div class="topbar">
  <div class="topbar-title"><span class="dot" aria-hidden="true"></span><span>Eomara AI</span></div>
  <button id="more" type="button" class="icon-btn" title="More" aria-label="More" aria-haspopup="menu" aria-expanded="false"><svg viewBox="0 0 16 16"><path d="M3.5 8h.01M8 8h.01M12.5 8h.01" stroke-width="2"/></svg></button>
  <button id="new" type="button" class="icon-btn" title="New chat" aria-label="New chat"><svg viewBox="0 0 16 16"><path d="M7.5 3H4a1.5 1.5 0 0 0-1.5 1.5V12A1.5 1.5 0 0 0 4 13.5h7.5A1.5 1.5 0 0 0 13 12V8.5"/><path d="M12.2 2.3a1.1 1.1 0 0 1 1.5 1.5L8.5 9l-2 .5.5-2z"/></svg></button>
</div>
<div id="list" role="log" aria-label="Chat"></div>
<div id="empty" class="empty">
  <h3>Eomara AI Agent</h3>
  <p>Ask about your code, or choose <b>Auto</b> below and describe a task.</p>
  <div class="quick">
    <button class="chip-btn" data-prompt="Explain the open file and highlight any bugs." data-mode="chat">Explain open file</button>
    <button class="chip-btn" data-prompt="Add unit tests for the open file and run them." data-mode="auto">Auto: add tests</button>
    <button class="chip-btn" data-prompt="Create a step-by-step plan to refactor this module." data-mode="plan">Plan refactor</button>
  </div>
</div>
<ol id="steps" aria-label="Agent steps" hidden></ol>
<div id="wait" role="alert" hidden>
  <b id="what"></b><br><small id="why"></small>
  <div class="row"><input id="instead" class="line" maxlength="2000" aria-label="What should it do instead?" placeholder="If not: what should it do instead? (optional)"></div>
  <div class="row"><button id="yes" class="btn-primary">Approve</button><button id="no" class="btn-sec">Reject</button><button id="diff" class="btn-sec">Show diff</button></div>
</div>
<div id="ask" role="alert" hidden>
  <b>The agent asks you</b><p id="question"></p>
  <div id="options" class="row"></div>
  <div class="row"><input id="own" class="line" maxlength="2000" aria-label="Your answer" placeholder="Your answer…"><button id="answer" class="btn-primary" disabled>Answer</button></div>
  <div class="row"><button id="leave" class="btn-sec">Let the agent decide</button></div>
  <small>Never write a password or a key here.</small>
</div>
<div id="plan" hidden><button id="carry" class="btn-primary">Carry out plan (Auto)</button><button id="carryAsk" class="btn-sec">Ask each step</button></div>
<p id="error" role="alert"></p>
<div class="composer-wrap">
  <div id="menu" class="menu" role="menu" hidden></div>
  <div id="composer" class="composer">
    <div id="attBar" class="att-bar"></div>
    <textarea id="text" rows="2" aria-label="Ask Eomara AI" placeholder="Ask about your code…"></textarea>
    <div class="bar">
      <button id="add" type="button" class="icon-btn" title="Add files and options" aria-label="Add files and options" aria-haspopup="menu" aria-expanded="false"><svg viewBox="0 0 16 16"><path d="M8 3v10M3 8h10"/></svg></button>
      <button id="mode" type="button" class="dd" title="How Eomara AI works" aria-label="Mode: Chat" aria-haspopup="menu" aria-expanded="false"><span>Chat</span><svg class="sm" viewBox="0 0 16 16"><path d="M4 6l4 4 4-4"/></svg></button>
      <button id="model" type="button" class="dd" title="Model" aria-label="Model" aria-haspopup="menu" aria-expanded="false"><span>Default model</span><svg class="sm" viewBox="0 0 16 16"><path d="M4 6l4 4 4-4"/></svg></button>
      <button id="effort" type="button" class="dd" title="Effort" aria-label="Effort" aria-haspopup="menu" aria-expanded="false" hidden><span>Effort</span><svg class="sm" viewBox="0 0 16 16"><path d="M4 6l4 4 4-4"/></svg></button>
      <span class="grow"></span>
      <span id="micTime" class="mic-time" hidden>0:00</span>
      <button id="mic" type="button" class="icon-btn" title="Dictate" aria-label="Dictate"><svg class="rest" viewBox="0 0 16 16"><rect x="5.75" y="1.75" width="4.5" height="7.5" rx="2.25"/><path d="M3.25 7.5a4.75 4.75 0 0 0 9.5 0M8 12.25v2"/></svg><svg class="stop" viewBox="0 0 16 16"><rect x="4.5" y="4.5" width="7" height="7" rx="1.5" fill="currentColor" stroke="none"/></svg><svg class="wait" viewBox="0 0 16 16"><path d="M8 2.5A5.5 5.5 0 1 1 2.5 8"/></svg></button>
      <button id="send" type="button" class="send-btn" title="Send" aria-label="Send" disabled><svg id="icSend" viewBox="0 0 16 16"><path d="M8 13V3M3.5 7.5L8 3l4.5 4.5"/></svg><svg id="icStop" viewBox="0 0 16 16" hidden><rect x="4" y="4" width="8" height="8" rx="1.5" fill="currentColor" stroke="none"/></svg></button>
    </div>
  </div>
</div>
<script nonce="${nonce}">
const vscode=acquireVsCodeApi(),$=(id)=>document.getElementById(id);
let busy=false,currentMode='chat',workflow=false,voiceReady=false;
let recording=null,recTimer=0,recSec=0;

const MODES=[
  ['chat','Chat','Answers questions, and changes nothing','Ask about your code…'],
  ['ask','Ask first','Waits for your OK before each change or command','Describe a task…'],
  ['edits','Accept edits','Changes files, and asks before commands','Describe a task…'],
  ['plan','Plan','Reads, writes a plan, and changes nothing','Describe what to plan…'],
  ['auto','Auto','Changes files and runs safe commands by itself','Describe a task…'],
  ['turbo','Turbo','As Auto, with the fewest stops','Describe a task…'],
];
const LEVELS=['low','medium','high','xhigh','max'];
const nameOf=(m)=>(MODES.find((x)=>x[0]===m)||['','Agent'])[1];
const svg=(d,cls)=>{const s=document.createElementNS('http://www.w3.org/2000/svg','svg');s.setAttribute('viewBox','0 0 16 16');if(cls)s.setAttribute('class',cls);const p=document.createElementNS('http://www.w3.org/2000/svg','path');p.setAttribute('d',d);s.append(p);return s;};
const ICON={
  save:'M8 2.2v7.6M4.8 6.8L8 10l3.2-3.2M2.8 13.2h10.4',
  file:'M9 1.8H4.5A1.2 1.2 0 0 0 3.3 3v10a1.2 1.2 0 0 0 1.2 1.2h7a1.2 1.2 0 0 0 1.2-1.2V5.5zM9 1.8v3.7h3.7',
  clip:'M13 7.5l-5.2 5.2a3.2 3.2 0 0 1-4.5-4.5l5.5-5.5a2.1 2.1 0 0 1 3 3l-5.5 5.5a1 1 0 0 1-1.5-1.5l5-5',
eye:'M1.5 8S4 3.8 8 3.8 14.5 8 14.5 8 12 12.2 8 12.2 1.5 8 1.5 8zM8 6.2a1.8 1.8 0 1 0 0 3.6 1.8 1.8 0 0 0 0-3.6',
  book:'M8 4.2C6.6 3 4.6 2.7 2.4 2.8v9.4c2.2-.1 4.2.2 5.6 1.4 1.4-1.2 3.4-1.5 5.6-1.4V2.8C11.4 2.7 9.4 3 8 4.2zM8 4.2v9.4',
  check:'M3 8.5l3.2 3.2L13 4.8',
  list:'M2.5 4.5l1 1 1.8-2M2.5 10.5l1 1 1.8-2M8 4.8h5.5M8 10.8h5.5',
  panel:'M3.5 2.5h9a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zM6.2 2.5v11',
  copy:'M6.5 5.5h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-6a1 1 0 0 1-1-1v-6a1 1 0 0 1 1-1zM3.5 10.5h-.2a1 1 0 0 1-1-1V3.3a1 1 0 0 1 1-1h6.2a1 1 0 0 1 1 1v.2',
  trash:'M2.5 4.2h11M5.5 4.2V3a1 1 0 0 1 1-1h3a1 1 0 0 1 1 1v1.2M12.2 4.2l-.6 8.8a1 1 0 0 1-1 1H5.4a1 1 0 0 1-1-1l-.6-8.8',
};

// One menu for every dropdown: arrow keys move, Enter chooses, Escape closes and goes back to the button.
let opener=null;
const closeMenu=(back)=>{if(!opener)return;const b=opener;opener=null;$('menu').hidden=true;b.setAttribute('aria-expanded','false');if(back)b.focus();};
const openMenu=(button,items,below,replace)=>{
  if(opener===button&&!replace)return closeMenu(true);
  closeMenu();
  const box=$('menu');box.replaceChildren();
  (below?document.body:document.querySelector('.composer-wrap')).append(box);
  box.classList.toggle('below',!!below);box.setAttribute('aria-label',button.title);
  items.forEach((it)=>{
    if(it==='-'){box.append(document.createElement('hr'));return;}
    if(it.title){const h=document.createElement('h4');h.textContent=it.title;box.append(h);return;}
    const b=document.createElement('button');b.type='button';b.tabIndex=-1;
    const pick=it.on!==undefined;
    b.setAttribute('role',pick?(it.toggle?'menuitemcheckbox':'menuitemradio'):'menuitem');
    if(pick)b.setAttribute('aria-checked',String(!!it.on));
    if(it.icon)b.append(svg(ICON[it.icon]));
    const t=document.createElement('span');t.className='txt';t.textContent=it.label;
    if(it.hint){const s=document.createElement('small');s.textContent=it.hint;t.append(s);}
    b.append(t);
    if(pick)b.append(svg(ICON.check,'tick'));
    b.onclick=()=>{closeMenu(true);it.run();};
    box.append(b);
  });
  box.hidden=false;opener=button;button.setAttribute('aria-expanded','true');
  (box.querySelector('[role=menuitemradio][aria-checked="true"]')||box.querySelector('button')).focus();
};
$('menu').onkeydown=(e)=>{
  const all=[...$('menu').querySelectorAll('button')],at=all.indexOf(document.activeElement);
  const to={ArrowDown:(at+1)%all.length,ArrowUp:(at-1+all.length)%all.length,Home:0,End:all.length-1}[e.key];
  if(to!==undefined){e.preventDefault();all[to].focus();}
  if(e.key==='Escape'){e.preventDefault();closeMenu(true);}
  if(e.key==='Tab')closeMenu();
};
addEventListener('pointerdown',(e)=>{if(opener&&!$('menu').contains(e.target)&&!opener.contains(e.target))closeMenu();});
addEventListener('blur',()=>closeMenu());

let models=[],model='',defaultModel='',levels=[],effort='',openFile='',withFile=true,attached=[],collections=[],knowledge='';
const post=(type,more)=>vscode.postMessage({type,...more});
const setMode=(m)=>{
  currentMode=m;const [,label,,hint]=MODES.find((x)=>x[0]===m);
  $('mode').firstElementChild.textContent=label;$('mode').setAttribute('aria-label','Mode: '+label);
  $('text').placeholder=hint;chips();
};
$('mode').onclick=()=>openMenu($('mode'),MODES.map(([id,label,hint])=>({label,hint,on:id===currentMode,run:()=>{setMode(id);$('text').focus();}})));
$('model').onclick=()=>{
  const cloud=(m)=>(m.includes('/')&&!m.startsWith('ollama/'))||/[-:]cloud$/i.test(m);
  const row=(m)=>({label:m,on:m===model,run:()=>post('model',{model:m})});
  const here=models.filter((m)=>!cloud(m)),there=models.filter(cloud);
  openMenu($('model'),[{label:'Default model',hint:defaultModel,on:!model,run:()=>post('model',{model:''})},
    ...(here.length?[{title:'On this computer'},...here.map(row)]:[]),...(there.length?[{title:'Cloud: your code is sent there'},...there.map(row)]:[])]);
};
$('effort').onclick=()=>{
  const active=effort?(levels.filter((l)=>LEVELS.indexOf(l[0])<=LEVELS.indexOf(effort)).pop()||levels[0])?.[0]||'':'';
  openMenu($('effort'),[{title:'Effort: higher is more thorough, and takes longer'},{label:'Automatic',hint:'As set in the app',on:!effort,run:()=>post('effort',{effort:''})},
    ...levels.map(([id,label,hint])=>({label,hint,on:id===active,run:()=>post('effort',{effort:id})}))]);
};
const addMenuItems=()=>[
  {label:'Upload files or images',icon:'clip',run:()=>post('pickFiles')},
  {label:'Mention a file of this project',icon:'file',run:()=>post('mention')},
  ...(currentMode==='chat'?['-',{label:'Send the open file along',icon:'eye',on:withFile,toggle:true,run:()=>{withFile=!withFile;chips();}},
]:currentMode!=='plan'?['-',{label:'Plan, work, check',hint:'For a large task: agents plan it, do it and check it',icon:'list',on:workflow,toggle:true,run:()=>{workflow=!workflow;chips();}}]:[]),
  ...(collections.length?[{title:'Answer from your documents'},...collections.map((k)=>({label:k.name,hint:k.documents+(k.documents===1?' document':' documents'),icon:'book',on:k.id===knowledge,toggle:true,run:()=>post('knowledge',{knowledge:k.id===knowledge?'':k.id})}))]:[]),
];
$('add').onclick=()=>{post('refreshKnowledge');openMenu($('add'),addMenuItems());};
$('more').onclick=()=>openMenu($('more'),[
  {label:'Review my changes',icon:'list',run:()=>post('review')},
  {label:'Write an architecture document',icon:'file',run:()=>{setMode('chat');$('text').value='/design-doc ';ready();$('text').focus();}},
  {label:'Open the whole app',icon:'panel',run:()=>post('openApp')},
],true);
document.querySelectorAll('.chip-btn').forEach((b)=>b.onclick=()=>{setMode(b.dataset.mode);$('text').value=b.dataset.prompt;ready();$('text').focus();});

const renderInline=(el,text)=>{
  const parts=text.split(/(\`[^\`\\n]+\`)/g);
  parts.forEach((p)=>{
    if(p.startsWith('\`')&&p.endsWith('\`')&&p.length>2){const c=document.createElement('code');c.className='inline';c.textContent=p.slice(1,-1);el.append(c);}
    else el.append(document.createTextNode(p));
  });
};
const fill=(at,content,thinking)=>{
  at.replaceChildren();
  if(thinking){
    const d=document.createElement('details');d.className='think';
    const s=document.createElement('summary');s.textContent='Thinking';
    const p=document.createElement('div');p.textContent=thinking;
    d.append(s,p);at.append(d);
  }
  content.split(/^\`\`\`.*$/m).forEach((part,i)=>{
    if(i%2){
      const wrap=document.createElement('div');wrap.className='code-wrap';
      const pre=document.createElement('pre');const code=part.replace(/^\\n/,'');pre.textContent=code;
      const cp=document.createElement('button');cp.type='button';cp.className='copy-btn';cp.textContent='Copy';
      cp.onclick=()=>{vscode.postMessage({type:'copy',text:code});cp.textContent='Copied';setTimeout(()=>cp.textContent='Copy',1200);};
      wrap.append(pre,cp);at.append(wrap);
    }else if(part){
      const span=document.createElement('span');renderInline(span,part);at.append(span);
    }
  });
};
// Where an answer comes from. Everything is put in as text.
const from=(at,s)=>{
  const open=(s.check&&s.check.open)||[],all=s.passages||[],used=all.filter((p)=>p.used),list=used.length?used:all;
  open.forEach((x)=>{const w=document.createElement('div');w.className='warn';w.textContent='Not fully in the sources: “'+x.text+'” '+x.why;at.append(w);});
  if(!list.length)return;
  const d=document.createElement('details');d.className='src';
  const t=document.createElement('summary');t.textContent=list.length+(list.length===1?' source':' sources')+' from '+s.name;d.append(t);
  list.forEach((p)=>{const b=document.createElement('div'),h=document.createElement('b');h.textContent='['+p.n+'] '+[p.name,p.place,p.heading].filter(Boolean).join(', ');b.append(h,p.text);d.append(b);});
  at.append(d);
};
const add=(m)=>{
  const e=document.createElement('div');e.className='m '+m.role;
  fill(e,m.content,m.thinking);
  const tags=[...(m.mode&&m.mode!=='chat'?[{label:nameOf(m.mode),cls:'mode'}]:[]),...(m.files||[]).map((f)=>({label:f,cls:''})),...(m.imageNames||[]).map((f)=>({label:f,cls:''}))];
  if(tags.length){
    const meta=document.createElement('div');meta.className='m-meta';
    tags.forEach((t)=>{const s=document.createElement('span');s.className='tag '+(t.cls||'');s.textContent=t.label;meta.append(s);});
    e.append(meta);
  }
  if(m.sources)from(e,m.sources);
  if(m.record){const r=document.createElement('div');r.className='rec';r.setAttribute('role','note');const b=document.createElement('b');b.textContent='Recorded by the engine: ';r.append(b,m.record);e.append(r);}
  if(m.id){
    const acts=document.createElement('div');acts.className='acts';
    const act=(icon,label,cls,run)=>{const b=document.createElement('button');b.type='button';b.className='icon-btn '+cls;b.title=label;b.setAttribute('aria-label',label);b.append(svg(ICON[icon]));b.onclick=run;acts.append(b);};
    act('copy','Copy','',()=>post('copy',{text:m.content}));
    if(m.role==='assistant'&&(m.content.length>800||/^# /.test(m.content))){
      act('file','Open as a Markdown file with its preview','',()=>post('document',{id:m.id}));
      act('save','Save as PDF','',()=>post('pdf',{id:m.id}));
    }
    act('trash','Delete message','del',()=>post('delete',{id:m.id}));
    e.append(acts);
  }
  $('list').append(e);return e;
};
const down=()=>{$('list').scrollTop=1e9};

const chip=(name,label,run)=>{
  const c=document.createElement('span');c.className='att-chip';
  const sp=document.createElement('span');sp.textContent=name;c.append(sp);
  const x=document.createElement('button');x.type='button';x.textContent='×';x.setAttribute('aria-label',label);x.onclick=run;
  c.append(x);$('attBar').append(c);return c;
};
const planned=()=>workflow&&!['chat','plan'].includes(currentMode);
// What goes along with the next message.
const chips=()=>{
  $('attBar').replaceChildren();
  if(currentMode==='chat'&&withFile&&openFile)chip(openFile,'Do not send the open file',()=>{withFile=false;chips();}).prepend(svg(ICON.eye,'sm'));
  const book=collections.find((k)=>k.id===knowledge);
  if(book)chip(book.name,'Do not answer from '+book.name,()=>post('knowledge',{knowledge:''})).prepend(svg(ICON.book,'sm'));
  if(planned())chip('Plan, work, check','Do not plan and check',()=>{workflow=false;chips();}).prepend(svg(ICON.list,'sm'));
  attached.forEach((a)=>{
    const c=chip(a.name,'Remove '+a.name,()=>post('removeAttachment',{id:a.id}));
    if(a.kind==='image'&&a.dataUrl){const img=document.createElement('img');img.src=a.dataUrl;img.alt='';c.prepend(img);}
  });
  ready();
};
const ready=()=>{$('send').disabled=!busy&&!$('text').value.trim()&&!attached.length;};

const setSendIcon=(isBusy)=>{
  const btn=$('send');
  btn.classList.toggle('stop',isBusy);
  btn.title=isBusy?'Stop':'Send';
  btn.setAttribute('aria-label',isBusy?'Stop':'Send');
  $('icSend').toggleAttribute('hidden',isBusy); // an SVG has no property for it
  $('icStop').toggleAttribute('hidden',!isBusy);
  ready();
};

// What the agent waits for: a yes to an action, or an answer to its question. The page is drawn again while somebody types, so only a new step empties the fields.
let step='';
const decide=(type,text)=>post(type,{text,step});
const typed=()=>{
  const why=$('instead').value.trim();
  $('yes').disabled=!!why;$('yes').title=why?'Reject sends your correction':'';$('no').textContent=why?'Reject and correct':'Reject';
  $('answer').disabled=!$('own').value.trim();
};
const waits=(w)=>{
  $('ask').hidden=!w||!w.question;$('wait').hidden=!w||!!w.question;
  if((w?w.step:'')===step)return;
  step=w?w.step:'';$('instead').value='';$('own').value='';typed();
  if(!w)return;
  $('question').textContent=w.question;
  $('options').replaceChildren(...w.options.map((o)=>{const b=document.createElement('button');b.type='button';b.className='btn-sec';b.textContent=o;b.onclick=()=>decide('approve',o);return b;}));
  if(!w.question){$('what').textContent=w.what;$('why').textContent=w.reason;$('diff').hidden=!w.file;}
};

addEventListener('message',({data:m})=>{
  if(m.type==='knowledge'){
    collections=m.collections||[];knowledge=m.knowledge||'';
    chips();
    if(opener===$('add'))openMenu($('add'),addMenuItems(),false,true);
    return;
  }
  if(m.type==='all'){
    busy=m.busy;voiceReady=!!m.voiceReady;
    $('list').replaceChildren();m.messages.forEach(add);
    $('empty').hidden=m.messages.length>0;
    setSendIcon(busy);
    models=m.models||[];model=m.model||'';defaultModel=m.defaultModel||'';levels=m.levels||[];effort=m.effort||'';openFile=m.openFile||'';attached=m.attachments||[];collections=m.collections||[];knowledge=m.knowledge||'';
    $('model').firstElementChild.textContent=(model||defaultModel||'Default model').replace(/^(anthropic|openai|gemini)\\//,'');
    $('model').title='Model: '+(model||(defaultModel?'default, '+defaultModel:'default'));$('model').setAttribute('aria-label',$('model').title);
    const level=levels.filter((l)=>LEVELS.indexOf(l[0])<=LEVELS.indexOf(effort)).pop()||levels[0];
    $('effort').hidden=!levels.length;$('effort').firstElementChild.textContent=effort&&level?level[1]:'Effort';$('effort').setAttribute('aria-label','Effort: '+(effort&&level?level[1]:'as set in the app'));
    chips();
    $('mic').title=voiceReady?'Dictate':'Dictate (Whisper is not set up yet)';
    $('plan').hidden=!m.plan;
    const stage={planning:'1 of 3: planning',working:'2 of 3: working',checking:'3 of 3: checking'}[m.stage];
    $('steps').hidden=!m.steps.length&&!stage;
    $('steps').replaceChildren(...(stage?[{tool:stage,detail:''}]:[]).concat(m.steps).map((s)=>{const e=document.createElement('li');e.textContent=s.tool+(s.detail?' '+s.detail:'')+(['denied','rejected'].includes(s.decision)?' (refused)':'');return e;}));
    waits(m.wait);
    $('error').textContent=m.error||'';
    down();
  }
  if(m.type==='part'){
    const l=$('list');let e=l.lastElementChild;
    if(!e||!e.classList.contains('assistant'))e=add({role:'assistant',content:''});
    fill(e,m.content,m.thinking);
    if(m.step){const s=document.createElement('div');s.className='m-meta';s.setAttribute('role','status');s.textContent=m.step;e.append(s);}
    down();
  }
  if(m.type==='open'){openFile=m.name;chips();}
  if(m.type==='error')$('error').textContent=m.text;
  if(m.type==='insert'){const t=$('text');t.setRangeText(m.text,t.selectionStart,t.selectionEnd,'end');ready();t.focus();}
  if(m.type==='fill'){$('text').value=m.text;ready();$('text').focus();}
  if(m.type==='voiceResult'){
    micLook('');
    if(m.text){const t=$('text');const sep=t.value&&!/\\s$/.test(t.value)?' ':'';t.value+=sep+m.text;ready();t.focus();}
  }
});

// Encode 16 kHz mono PCM WAV for local whisper.cpp transcription
const encodeWav=(pcm)=>{
  const v=new DataView(new ArrayBuffer(44+pcm.length*2));
  const w=(at,s)=>{for(let i=0;i<s.length;i++)v.setUint8(at+i,s.charCodeAt(i));};
  w(0,'RIFF');v.setUint32(4,36+pcm.length*2,true);w(8,'WAVEfmt ');v.setUint32(16,16,true);
  v.setUint16(20,1,true);v.setUint16(22,1,true);v.setUint32(24,16000,true);v.setUint32(28,32000,true);
  v.setUint16(32,2,true);v.setUint16(34,16,true);w(36,'data');v.setUint32(40,pcm.length*2,true);
  let peak=0;
  for(let i=0;i<pcm.length;i++){peak=Math.max(peak,Math.abs(pcm[i]));v.setInt16(44+i*2,Math.max(-1,Math.min(1,pcm[i]))*0x7fff,true);}
  return {buf:new Uint8Array(v.buffer),silent:peak<0.01};
};
const toBase64=(bytes)=>{let bin='';for(let i=0;i<bytes.length;i+=0x8000)bin+=String.fromCharCode(...bytes.subarray(i,i+0x8000));return btoa(bin);};

const micLook=(state)=>{ // '', 'recording' or 'working'
  const b=$('mic');b.classList.toggle('recording',state==='recording');b.classList.toggle('working',state==='working');
  b.disabled=state==='working';$('micTime').hidden=state!=='recording';
  b.setAttribute('aria-label',state==='recording'?'Stop and use the words':state==='working'?'Turning speech into text':'Dictate');
};
// VS Code itself refuses the microphone to every side bar, so there is nothing that the person could allow.
const NO_MIC='VS Code does not let a side bar use the microphone. Dictate in Eomara AI in your browser: run "Eomara AI: Open the App in the Browser".';
const toggleMic=async()=>{
  if(recording){recording.stop();return;}
  $('error').textContent='';
  if(!voiceReady){$('error').textContent='Local Whisper is not set up yet. On macOS run: bash scripts/engines.sh voice. On Windows or Linux, install whisper-cli and put ggml-small-q5_1.bin in models/whisper of your EOMARA_ENGINE folder.';return;}
  if(!navigator.mediaDevices?.getUserMedia){$('error').textContent=NO_MIC;return;}
  try{
    const stream=await navigator.mediaDevices.getUserMedia({audio:{channelCount:1,echoCancellation:true,noiseSuppression:true}});
    const chunks=[];
    const mr=new MediaRecorder(stream);
    mr.ondataavailable=(e)=>{if(e.data.size)chunks.push(e.data);};
    mr.onstop=async()=>{
      clearInterval(recTimer);stream.getTracks().forEach((t)=>t.stop());recording=null;
      micLook('working');
      try{
        const blob=new Blob(chunks,{type:mr.mimeType});
        const ctx=new AudioContext();
        const decoded=await ctx.decodeAudioData(await blob.arrayBuffer());
        await ctx.close();
        const off=new OfflineAudioContext(1,Math.max(1,Math.ceil(decoded.duration*16000)),16000);
        const src=off.createBufferSource();src.buffer=decoded;src.connect(off.destination);src.start();
        const rendered=await off.startRendering();
        const {buf,silent}=encodeWav(rendered.getChannelData(0));
        if(silent){micLook('');$('error').textContent='No speech detected.';return;}
        vscode.postMessage({type:'transcribe',wavBase64:toBase64(buf)});
      }catch(err){micLook('');$('error').textContent='Could not process recording: '+(err.message||err);}
    };
    recording=mr;recSec=0;$('micTime').textContent='0:00';micLook('recording');
    recTimer=setInterval(()=>{recSec++;$('micTime').textContent=Math.floor(recSec/60)+':'+String(recSec%60).padStart(2,'0');},1000);
    mr.start();
  }catch(err){$('error').textContent=err.name==='NotAllowedError'?NO_MIC:'The microphone could not be used: '+(err.message||err);}
};

// Drag & drop or paste files/images into the composer
const readDropped=async(fileList)=>{
  const out=[];
  for(const f of [...fileList]){
    if(f.type.startsWith('image/')){
      const dataUrl=await new Promise((res)=>{const r=new FileReader();r.onload=()=>res(String(r.result||''));r.readAsDataURL(f);});
      out.push({name:f.name||'pasted-image.png',kind:'image',dataUrl});
    }else{
      const text=await f.text();
      out.push({name:f.name,kind:'file',text});
    }
  }
  if(out.length)vscode.postMessage({type:'dropFiles',files:out});
};
const comp=$('composer');
comp.addEventListener('dragover',(e)=>{e.preventDefault();comp.classList.add('drag');});
comp.addEventListener('dragleave',()=>comp.classList.remove('drag'));
comp.addEventListener('drop',(e)=>{e.preventDefault();comp.classList.remove('drag');if(e.dataTransfer?.files?.length)void readDropped(e.dataTransfer.files);});
$('text').addEventListener('paste',(e)=>{if(e.clipboardData?.files?.length){e.preventDefault();void readDropped(e.clipboardData.files);}});

const go=()=>{
  if(busy)return vscode.postMessage({type:'stop'});
  const text=$('text').value;
  if(!text.trim()&&!attached.length)return;
  $('error').textContent='';$('text').value='';ready();
  post('send',{text,mode:currentMode,context:withFile,workflow:planned()});
};
$('mic').onclick=()=>void toggleMic();
$('text').oninput=ready;
$('instead').oninput=$('own').oninput=typed;
$('yes').onclick=()=>decide('approve','');
$('no').onclick=()=>decide('reject',$('instead').value.trim());
$('answer').onclick=()=>decide('approve',$('own').value.trim());
$('leave').onclick=()=>decide('reject','');
$('own').onkeydown=(e)=>{if(e.key==='Enter'&&!e.isComposing&&$('own').value.trim())$('answer').click();};
$('diff').onclick=()=>vscode.postMessage({type:'diff'});
$('carry').onclick=()=>{setMode('auto');vscode.postMessage({type:'send',text:'Carry out the plan.',mode:'auto'});};
$('carryAsk').onclick=()=>{setMode('ask');vscode.postMessage({type:'send',text:'Carry out the plan.',mode:'ask'});};
$('send').onclick=go;
$('new').onclick=()=>vscode.postMessage({type:'new'});
$('text').onkeydown=(e)=>{if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();if(!busy)go();}};
vscode.postMessage({type:'ready'});
</script></body></html>`;
}
