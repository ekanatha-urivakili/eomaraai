import type { ModelList } from '../api/types';

// How much work a model puts into an answer. The engine decides what each model gets; this is only what the page shows.

export type Effort = 'low' | 'medium' | 'high' | 'xhigh' | 'max';
export const LEVELS: readonly (readonly [Effort, string, string])[] = [
  ['low', 'Low', 'Short and quick'], ['medium', 'Medium', 'A balance of speed and care'], ['high', 'High', 'Thinks first, and checks more'],
  ['xhigh', 'Extra', 'For long and hard tasks'], ['max', 'Max', 'As thorough as the model can be'],
];
export const isEffort = (v: unknown): v is Effort => LEVELS.some(([id]) => id === v);
export const effortName = (v: unknown) => LEVELS.find(([id]) => id === v)?.[1] ?? '';

type Model = ModelList['installed'][number] | undefined;
export const levelsOf = (m: Model): Effort[] => (m?.efforts ?? []).filter(isEffort);
/** What the model does when nobody chooses. Levels that the app makes itself start at medium, which changes nothing. */
export const usualOf = (m: Model): Effort | '' => (isEffort(m?.effort) ? m.effort : m?.efforts?.length && m.effort_by !== 'model' ? 'medium' : '');
/** The level that this model will really use: the same, else the next lower one, else its lowest. As in effort.rs. */
export function nearest(wanted: unknown, has: Effort[]): Effort | '' {
  if (!isEffort(wanted)) return '';
  const rank = (e: Effort) => LEVELS.findIndex(([id]) => id === e);
  const lower = has.filter((e) => rank(e) <= rank(wanted));
  return lower.at(-1) ?? has[0] ?? '';
}
export const usedEffort = (m: Model, wanted: unknown) => nearest(wanted, levelsOf(m)) || usualOf(m);
/** The next level up, for one more try. */
export const above = (m: Model, now: unknown): Effort | '' => {
  const l = levelsOf(m);
  const i = l.indexOf(now as Effort);
  return i < 0 ? '' : l[i + 1] ?? '';
};

/** What the level means for a model that has no such setting of its own. */
export const explain = (m: Model) => (m?.effort_by === 'thinking' ? 'This model can only think or not think. High lets it think before it answers. Low and Medium do not.'
  : m?.effort_by === 'guidance' ? 'This model has no such setting. The app asks it to be brief or thorough, and gives agents fewer or more steps.' : '');
