import { useEffect, useState } from 'react';
import { api } from '../api/client';

/** What is typed after an @ at the end of the text. */
export const mention = (text: string) => /(?:^|\s)@([^\s@]*)$/.exec(text)?.[1];

/** A goal in which @ finds files of the folder. */
export function GoalBox({ label, value, change, folder, rows = 3, placeholder, needed = true }: { label: string; value: string; change(v: string): void; folder: string; rows?: number; placeholder?: string; needed?: boolean }) {
  const [found, setFound] = useState<string[]>([]);
  const q = mention(value);
  useEffect(() => {
    if (q === undefined || !folder) { setFound([]); return; }
    let live = true;
    const t = setTimeout(() => {
      api<{ files: string[] }>(`/api/workspace/files?folder=${encodeURIComponent(folder)}&q=${encodeURIComponent(q)}`).then((r) => { if (live) setFound(r.files.slice(0, 8)); }, () => undefined);
    }, 150);
    return () => { live = false; clearTimeout(t); };
  }, [q, folder]);
  const take = (path: string) => { change(value.slice(0, value.length - (q?.length ?? 0)) + path + ' '); setFound([]); };
  return (
    <div className="stack-sm">
      <label className="field"><span>{label}</span>
        <textarea className="input area" rows={rows} maxLength={8000} placeholder={placeholder} value={value} onChange={(e) => change(e.target.value)} required={needed} /></label>
      {found.length > 0 && q !== undefined && <div className="chips" role="group" aria-label="Files">{found.map((p) => <button key={p} className="chip mono" type="button" onClick={() => take(p)}>{p}</button>)}</div>}
    </div>
  );
}
