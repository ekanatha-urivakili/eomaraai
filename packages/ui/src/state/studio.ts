import { beforeLeaving, navigate } from './app';
import { createStore } from './store';

/** A file of a chat whose style the Carousel Studio is asked to take. */
export const studio = createStore<{ file: { id: string; name: string } | null }>({ file: null });
beforeLeaving(() => studio.set({ file: null }));

export function takeStyle(file: { id: string; name: string }): void {
  studio.set({ file: { id: file.id, name: file.name } });
  navigate('/app/create');
}
