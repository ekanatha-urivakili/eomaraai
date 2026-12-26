import { api } from '../api/client';
import type { Collection } from '../api/types';
import { app, beforeLeaving } from './app';
import { createStore } from './store';

/** The collections of the person. embedder: a model that finds documents by meaning, if there is one. */
export const knowledge = createStore<{ list: Collection[] | null; embedder: string }>({ list: null, embedder: '' });
beforeLeaving(() => knowledge.set({ list: null, embedder: '' }));

export async function refreshKnowledge(): Promise<void> {
  const who = app.get().user?.id;
  const got = await api<{ knowledge: Collection[]; embedder: string | null }>('/api/knowledge');
  if (app.get().user?.id !== who) return;
  knowledge.set({ list: got.knowledge, embedder: got.embedder ?? '' });
}
