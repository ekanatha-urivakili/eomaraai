import { isInstalled, isIOS } from '../pwa';
import { app, navigate, setPrefs, showTranscript, transcriptOf } from '../state/app';
import { pilotStore } from '../state/pilot';
import { useStore } from '../state/store';
import { Icon, type IconName } from '../shell/Icon';
import { imageModel } from '../lib/media';
import { chooseMode, MODES } from '../lib/look';
import { askToSignOut, canSignOut } from './account';

export function More() {
  const user = useStore(app, (s) => s.user);
  const name = useStore(app, (s) => s.name);
  const prefs = useStore(app, (s) => s.prefs);
  const unread = useStore(app, (s) => s.unread);
  const models = useStore(app, (s) => s.models);
  const pilotOn = useStore(pilotStore, (s) => !!s.pilot?.on);
  const pictureModels = models?.image_models;
  return (
    <div className="page page-wide" data-scroller="1">
      <h1>All tools</h1>
      <div className="group">
        <div className="cell"><span className="avatar">{(name || (user?.email_set === false ? 'Local' : user?.email) || 'U').slice(0, 2).toUpperCase()}</span><span className="cell-main"><b>{name || (user?.email_set === false ? 'Local profile' : user?.email.split('@')[0])}</b><small>{user?.email_set === false ? 'No email set' : user?.email}</small></span></div>
      </div>
      <div className="group">
        <button className="cell" type="button" onClick={() => navigate('/app/dot')}><Icon name="dot" /><span className="cell-main"><b>Dot</b><small>Notes to yourself, and from the app</small></span>{unread > 0 && <b className="badge">{unread}</b>}<Icon name="chevron-r" size="sm" /></button>
        <Go page="knowledge" icon="book" label="Knowledge" hint="Answers from your own documents, with their sources" />
        <Go page="pilot" icon="mic" label="Pilot" hint={(pilotOn ? 'On. ' : '') + 'Control your computer by voice or text'} />
        <Go page="agents" icon="cpu" label="Agents" hint="Tasks for one agent or a team, with your approval" />
        <Go page="create" icon="image" label="Create" hint="Carousels, pictures, GIFs and videos" />
        <Go page="space" icon="space" label="Space" hint="Documents for later chats, and folders for agents" />
        <Go page="code-review" icon="check" label="Code review" hint="Review git changes, apply fixes, and undo changes of agents" />
        <Go page="github" icon="branch" label="GitHub" hint="Repositories for a time you choose, pull requests, and tests" />
        <Go page="work" icon="folder" label="Project" hint="Changes to commit, files, and a terminal" />
        <Go page="planned" icon="refresh" label="Planned tasks" hint="Agents that start at a time you choose" />
        <Go page="jobs" icon="work" label="Jobs" hint="Search job boards every day, by your rules" />
        <Go page="guide" icon="bulb" label="Guide &amp; FAQs" hint="Every feature, Ollama / OpenAI / Claude setup, and examples" />
      </div>
      <Install />
      <h2>Appearance</h2>
      <div className="group">
        <div className="segments" role="radiogroup" aria-label="Color mode">
          {MODES.map(([mode, label]) => (
            <label key={mode}><input type="radio" name="mode" checked={prefs.color_mode === mode} onChange={() => chooseMode(mode)} /><span>{label}</span></label>
          ))}
        </div>
        <label className="cell"><span className="cell-main"><b>Enter sends</b><small>With a keyboard. Shift and Enter makes a new line.</small></span>
          <input className="toggle" type="checkbox" role="switch" checked={prefs.send_on_enter} onChange={(e) => setPrefs({ send_on_enter: e.target.checked })} /></label>
        <label className="cell"><span className="cell-main"><b>Show thinking</b><small>Opens the thoughts of a model by itself</small></span>
          <input className="toggle" type="checkbox" role="switch" checked={['thinking', 'verbose'].includes(transcriptOf(prefs))} onChange={(e) => showTranscript(e.target.checked ? 'thinking' : 'normal')} /></label>
        {!!pictureModels && pictureModels.length > 1 && <label className="cell"><span className="cell-main"><b>Picture model</b><small>For /generate-image. Photos are changed by one that can</small></span>
          <select className="access" value={imageModel(models, prefs.image_model)?.id} onChange={(e) => setPrefs({ image_model: e.target.value })}>{pictureModels.map((m) => <option key={m.id} value={m.id}>{m.name}</option>)}</select></label>}
      </div>
      <h2>Account and app</h2>
      <div className="group">
        <Go page="settings" icon="gear" label="Settings" hint="Account, look, effort, alerts, wellbeing, desktop app" />
        <Go page="memory" icon="bulb" label="Memory" hint="What the app remembers about you, and your earlier chats" />
        <Go page="security" icon="shield" label="Security" hint="Touch ID, Face ID or Windows Hello, password, profiles, devices" />
        <Go page="data" icon="archive" label="Your data" hint="Usage, files, export and delete" />
        <Go page="models" icon="cpu" label="Models and keys" hint="Ollama, Claude, OpenAI and Gemini" />
        <Go page="computer" icon="download" label="Editor and command line" hint="The VS Code extension and the eomara command" />
        <Go page="plugins" icon="plugin" label="Tool servers" hint="Buffer, and tools for agents over MCP" />
        <Go page="inbox" icon="mail" label="Mail" hint="What the app sent to your address" />
        <Go page="logs" icon="logs" label="Logs" hint="Problems, state, and your sign-ins" />
      </div>
      {canSignOut(user) && <div className="group">
        <button className="cell danger" type="button" onClick={askToSignOut}><Icon name="logout" /><span className="cell-main"><b>Sign out</b></span></button>
      </div>}
    </div>
  );
}

function Go({ page, icon, label, hint }: { page: string; icon: IconName; label: string; hint: string }) {
  return <button className="cell" type="button" onClick={() => navigate('/app/' + page)}><Icon name={icon} /><span className="cell-main"><b>{label}</b><small>{hint}</small></span><Icon name="chevron-r" size="sm" /></button>;
}

function Install() {
  if (isInstalled()) return null;
  const secure = window.isSecureContext;
  return (
    <details className="group install">
      <summary className="cell"><Icon name="download" /><span className="cell-main"><b>Install this app</b><small>{isIOS() ? 'On your Home Screen' : 'In the Dock'}</small></span><Icon name="chevron" size="sm" /></summary>
      {!secure ? <p>Open the app at its https address first. The steps are in docs/STATUS.md.</p> : isIOS() ? (
        <ol><li>Open this page in Safari and tap <b>Share</b>.</li><li>Choose <b>Add to Home Screen</b>.</li><li>Keep <b>Open as Web App</b> on, and tap <b>Add</b>.</li><li>Sign in once more. The installed app has its own session.</li></ol>
      ) : (
        <ol><li>Safari: <b>File → Add to Dock</b>.</li><li>Chrome: the install icon at the end of the address bar.</li></ol>
      )}
    </details>
  );
}
