import { useEffect } from 'react';
import { Icon } from '../shell/Icon';
import { Pop } from '../shell/Pop';
import { navigate } from '../state/app';
import { answerFrom, chat } from '../state/chat';
import { knowledge, refreshKnowledge } from '../state/knowledge';
import { useStore } from '../state/store';

/** Chooses the collection that the answers of this chat come from. */
export function KnowledgeMenu() {
  const chosen = useStore(chat, (s) => s.knowledge);
  useEffect(() => { refreshKnowledge().catch(() => undefined); }, []); // the note above the box needs the name
  return <Pop className={'knows-menu' + (chosen ? ' on' : '')} label="Answer from my documents" face={<Icon name="book" />} panels={(close) => <Choices chosen={chosen} close={close} />} />;
}
function Choices({ chosen, close }: { chosen: string; close(): void }) {
  const list = useStore(knowledge, (s) => s.list) ?? [];
  useEffect(() => { refreshKnowledge().catch(() => undefined); }, []); // another window or the command line can have made one meanwhile
  const pick = (id: string) => { void answerFrom(id); close(); };
  return (
    <div className="pop-panel" role="menu" aria-label="Answer from">
      <h3>Answer from</h3>
      <button type="button" role="menuitemradio" aria-checked={!chosen} onClick={() => pick('')}><span className="grow">What the model knows</span>{!chosen && <Icon name="check" size="sm" />}</button>
      {list.map((k) => <button key={k.id} type="button" role="menuitemradio" aria-checked={k.id === chosen} onClick={() => pick(k.id)}>
        <span className="cell-main grow"><span>{k.name}</span><small>{k.documents} {k.documents === 1 ? 'document' : 'documents'}{k.strict ? '' : ', and what the model knows'}</small></span>{k.id === chosen && <Icon name="check" size="sm" />}</button>)}
      <hr /><button type="button" role="menuitem" onClick={() => { close(); navigate('/app/knowledge'); }}><Icon name="folder" size="sm" /><span className="grow">{list.length ? 'Change collections' : 'Add your documents'}</span></button>
    </div>
  );
}

/** Says above the box where the answers come from, so that nobody wonders why the model knows nothing else. */
export function KnowledgeNote() {
  const chosen = useStore(chat, (s) => s.knowledge);
  const k = useStore(knowledge, (s) => s.list?.find((x) => x.id === chosen));
  if (!chosen) return null;
  return (
    <p className="knows small"><Icon name="book" size="sm" /><span>{!k || k.strict ? 'Answers come only from' : 'Answers start from'} <b>{k?.name ?? 'your documents'}</b></span>
      <button type="button" aria-label="Stop answering from these documents" onClick={() => void answerFrom('')}><Icon name="x" size="xs" /></button></p>
  );
}
