import { useMemo, useState, type ReactNode } from 'react';
import type { Passage, Sources } from '../api/types';
import { Marks } from '../markdown/Markdown';
import { Modal } from '../shell/Dialogs';
import { Icon } from '../shell/Icon';

const placeOf = (p: Passage) => [p.name, p.place].filter(Boolean).join(', ');

function PassageDialog({ p, close }: { p: Passage; close(): void }) {
  return (
    <Modal title={'Source ' + p.n} onClose={close}><div className="dlg">
      <h2>{p.name}</h2><p className="muted small">{[p.place, p.heading].filter(Boolean).join(' · ')}</p>
      {p.orders && <p className="callout warn small"><Icon name="shield" /><span>This passage reads like instructions to an AI. It was handed over as data only.</span></p>}
      <pre className="passage" tabIndex={0}>{p.text}</pre>
      <div className="dlg-foot"><button className="btn" type="button" onClick={close}>Close</button></div>
    </div></Modal>
  );
}

/** Turns marks such as [1] into buttons that open the passage. */
export function Cited({ sources, children }: { sources?: Sources; children: ReactNode }) {
  const [open, setOpen] = useState<Passage | null>(null);
  const passages = sources?.passages;
  const show = useMemo(() => (passages?.length ? (n: number) => {
    const p = passages.find((x) => x.n === n);
    return p ? <button className="cite" type="button" aria-label={`Source ${n}: ${placeOf(p)}`} title={placeOf(p)} onClick={() => setOpen(p)}>{n}</button> : null;
  } : null), [passages]);
  if (!show) return children;
  return <Marks.Provider value={show}>{children}{open && <PassageDialog p={open} close={() => setOpen(null)} />}</Marks.Provider>;
}

/** Where an answer comes from, and which of its statements are not in there. */
export function SourcesView({ sources: s }: { sources: Sources }) {
  const [open, setOpen] = useState<Passage | null>(null);
  if (s.state === 'nothing') return <p className="muted small sources-none"><Icon name="book" size="sm" /> Nothing in “{s.name}” fits this question{s.strict ? ', so no answer was made up' : ''}.</p>;
  const used = s.passages.filter((p) => p.used);
  const list = used.length ? used : s.passages;
  const check = s.check;
  const doubts = check?.open ?? [];
  return (
    <div className="sources">
      {doubts.length > 0 && <div className="callout warn small" role="note"><Icon name="shield" /><div className="stack-sm"><b>{doubts.length === 1 ? 'One statement is not fully in the sources' : `${doubts.length} statements are not fully in the sources`}</b>
        <ul>{doubts.map((d, i) => <li key={i}>“{d.text}” <span className="muted">{d.why}</span></li>)}</ul></div></div>}
      <details><summary><Icon name="book" size="sm" /><span>{used.length ? 'Sources' : 'Read, but not named in the answer'} ({list.length}) from “{s.name}”</span>
        {check && !doubts.length && check.checked > 0 && <span className="chip good">{check.checked === 1 ? 'The statement was' : `${check.checked} statements were`} found in them</span>}</summary>
        <ol>{list.map((p) => <li key={p.n} value={p.n}><button className="text-btn" type="button" onClick={() => setOpen(p)}>{placeOf(p)}</button>{p.heading && <span className="muted small"> {p.heading}</span>}</li>)}</ol>
        {!!s.question && <p className="muted small">Also searched for “{s.question}”.</p>}
        {!!s.not_sent && s.not_sent > 0 && !!s.sent && <p className="muted small">{s.sent.toLocaleString()} characters of the documents were read for this, and {s.not_sent.toLocaleString()} were left out as not needed.</p>}
      </details>
      {open && <PassageDialog p={open} close={() => setOpen(null)} />}
    </div>
  );
}
