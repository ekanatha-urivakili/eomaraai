import { useEffect, useRef, useState } from 'react';
import { above, effortName, explain, LEVELS, levelsOf, usedEffort, usualOf } from '../lib/effort';
import { Icon } from '../shell/Icon';
import { Pop } from '../shell/Pop';
import { app, currentModel, groupModels, installed, labelOf, navigate, providerOf, setPrefs } from '../state/app';
import { chat } from '../state/chat';
import { useStore } from '../state/store';

const FEW = 6;

/** The model, and how much work it puts into an answer. Both stay as chosen, on every device. */
export function ModelMenu() {
  const models = useStore(app, (s) => s.models);
  const model = useStore(app, () => currentModel());
  const wanted = useStore(app, (s) => s.prefs.effort);
  const temporary = useStore(chat, (s) => s.temporary);
  const [sub, setSub] = useState<'' | 'effort' | 'models'>('');
  const before = useRef(sub);
  useEffect(() => { // the keyboard goes along into the second menu, and back to where it was opened
    const from = before.current;
    before.current = sub;
    const at = sub ? '.model-menu .pop-panel:not(.main) ' : '.model-menu .main ';
    if (sub !== from) (document.querySelector<HTMLElement>(at + (sub ? '[aria-checked="true"]' : `[data-sub="${from}"]`)) ?? document.querySelector<HTMLElement>(at + 'button'))?.focus();
  }, [sub]);
  const all = models?.models ?? [];
  if (!all.length) return null;
  const info = installed(model);
  const levels = levelsOf(info);
  const used = usedEffort(info, wanted);
  const usual = usualOf(info);
  // The chosen one is always among the first, wherever it stands in the list.
  const few = all.length <= FEW ? all : [...new Set([...all.slice(0, FEW - 1), model])];
  const pick = (name: string, close: () => void) => { setPrefs({ default_model: name }); close(); };
  const badge = (name: string) => (name === models?.default ? <span className="tag">Default</span> : providerOf(name) ? <span className="tag cloud">{providerOf(name)}</span> : null);
  const item = (name: string, close: () => void, key?: number) => (
    <button key={name} type="button" role="menuitemradio" aria-checked={name === model} onClick={() => pick(name, close)}>
      <span className="grow">{labelOf(name)}</span>{badge(name)}{name === model ? <Icon name="check" size="sm" /> : key && key < 10 ? <kbd aria-hidden="true">{key}</kbd> : null}</button>
  );
  const toAgent = (close: () => void) => {
    app.set({ agentPreset: { agent: 'engineer', goal: chat.get().draft.trim(), workflow: true } });
    close();
    navigate('/app/agents');
  };
  return (
    <Pop className={sub ? 'model-menu in-sub' : 'model-menu'} opener="model" label={`Model ${labelOf(model)}${used ? `, effort ${effortName(used)}` : ''}`} onClose={() => setSub('')}
      face={<><b>{labelOf(model)}</b>{used && <span className="muted">{effortName(used)}</span>}<Icon name="chevron" size="xs" /></>}
      onKey={(key, close) => {
        const name = few[Number(key) - 1];
        if (sub === '' && name) { pick(name, close); return true; }
        const target = document.activeElement as HTMLElement | null;
        if (key === 'ArrowRight' && target?.dataset.sub) { target.click(); return true; }
        if (key === 'ArrowLeft' && sub) { setSub(''); return true; }
        return false;
      }}
      panels={(close) => <>
        {sub === 'effort' && <div className="pop-panel" role="menu" aria-label="Effort">
          <h3 className="pop-title">Effort</h3>
          <button className="pop-back" type="button" role="menuitem" onClick={() => setSub('')}><Icon name="arrow-left" size="sm" />Effort</button>
          <p>Higher effort means more thorough answers. They take longer{providerOf(model) ? ', and cost more tokens.' : '.'}</p>
          {LEVELS.filter(([id]) => levels.includes(id)).map(([id, name, hint]) => (
            <button key={id} type="button" role="menuitemradio" aria-checked={id === used} onClick={() => { setPrefs({ effort: id }); close(); }}>
              <span className="cell-main grow"><span>{name}</span><small>{hint}</small></span>
              {id === usual && <span className="tag">Usual</span>}{id === 'max' && <span className="tag warn">Slowest</span>}{id === used && <Icon name="check" size="sm" />}</button>
          ))}
          {explain(info) && <p>{explain(info)}</p>}
          {!temporary && <><hr /><button type="button" role="menuitem" onClick={() => toAgent(close)}><Icon name="spark" size="sm" />
            <span className="cell-main grow"><span>Plan, work, check</span><small>For large coding tasks: agents plan it, do it and check it</small></span><Icon name="chevron-r" size="sm" /></button></>}
        </div>}
        {sub === 'models' && <div className="pop-panel" role="menu" aria-label="More models">
          <h3 className="pop-title">All models</h3>
          <button className="pop-back" type="button" role="menuitem" onClick={() => setSub('')}><Icon name="arrow-left" size="sm" />All models</button>
          {groupModels(models).map((g) => <div key={g.provider} role="group" aria-label={g.provider}><h3>{g.provider}</h3>{g.models.map((name) => item(name, close))}</div>)}
          <hr /><button type="button" role="menuitem" onClick={() => { close(); navigate('/app/models'); }}><Icon name="cpu" size="sm" /><span className="grow">Get models, add keys</span></button>
        </div>}
        <div className="pop-panel main" role="menu" aria-label="Model">
          <h3>Model</h3>
          {few.map((name, i) => item(name, close, i + 1))}
          <hr />
          {levels.length > 0 && <button type="button" role="menuitem" data-sub="effort" aria-haspopup="menu" aria-expanded={sub === 'effort'} onClick={() => setSub(sub === 'effort' ? '' : 'effort')}><span className="grow">Effort</span><span className="muted">{effortName(used)}</span><Icon name="chevron-r" size="sm" /></button>}
          <button type="button" role="menuitem" data-sub="models" aria-haspopup="menu" aria-expanded={sub === 'models'} onClick={() => setSub(sub === 'models' ? '' : 'models')}><span className="grow">More models</span><Icon name="chevron-r" size="sm" /></button>
        </div>
      </>} />
  );
}

/** The levels as a dropdown, for a form. An empty value leaves it to the settings or the model. */
export function EffortField({ label = 'Effort', model, value, automatic, change }: { label?: string; model: string; value: string; automatic?: string; change(value: string): void }) {
  const info = useStore(app, () => installed(model));
  const levels = levelsOf(info);
  const preset = usedEffort(info, automatic);
  return (
    <label className="field"><span>{label}</span><select className="input" aria-label={label} value={value} disabled={!levels.length} onChange={(e) => change(e.target.value)}>
      <option value="">Automatic{preset ? ` (${effortName(preset)})` : ''}</option>
      {LEVELS.filter(([id]) => levels.includes(id) || id === value).map(([id, name, hint]) => <option key={id} value={id}>{name}: {hint.toLowerCase()}</option>)}</select></label>
  );
}
export const moreEffort = (model: string, now?: string) => above(installed(model), usedEffort(installed(model), now ?? ''));
