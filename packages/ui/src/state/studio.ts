import { beforeLeaving, navigate } from './app';
import { createStore } from './store';

/** What the Carousel Studio is asked to open: a file of a chat whose style it takes, or a saved deck. */
export const studio = createStore<{ file: { id: string; name: string } | null; deck: string }>({ file: null, deck: '' });
beforeLeaving(() => studio.set({ file: null, deck: '' }));

export function takeStyle(file: { id: string; name: string }): void {
  studio.set({ file: { id: file.id, name: file.name } });
  navigate('/app/create');
}

export function openDeck(id: string): void {
  studio.set({ deck: id });
  navigate('/app/create');
}
