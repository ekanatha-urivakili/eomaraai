import { expect, it } from 'vitest';
import { above, effortName, explain, levelsOf, nearest, usedEffort, usualOf } from './effort';

const local = { name: 'a', efforts: ['low', 'medium', 'high'], effort_by: 'thinking' };
const cloud = { name: 'b', efforts: ['low', 'medium', 'high', 'max'], effort: 'high', effort_by: 'model' };

it('shows the level that a model will really use', () => {
  expect(nearest('max', levelsOf(local))).toBe('high');
  expect(nearest('xhigh', levelsOf(cloud))).toBe('high');
  expect(nearest('low', ['medium', 'high'])).toBe('medium');
  expect(nearest('huge', levelsOf(cloud))).toBe('');
  expect(usedEffort(cloud, '')).toBe('high');
  expect(usedEffort(local, '')).toBe('medium');
  expect(usedEffort(undefined, 'max')).toBe('');
});

it('says nothing about a default that is not known', () => {
  expect(usualOf({ name: 'c', efforts: ['low', 'high'], effort_by: 'model' })).toBe('');
  expect(explain(cloud)).toBe('');
  expect(explain(local)).toContain('think');
  expect([effortName('xhigh'), effortName(undefined)]).toEqual(['Extra', '']);
});

it('offers one more try only where there is a higher level', () => {
  expect(above(cloud, 'high')).toBe('max');
  expect(above(cloud, 'max')).toBe('');
  expect(above(local, 'medium')).toBe('high');
  expect(above({ name: 'c', efforts: ['low', 'high'], effort_by: 'model' }, '')).toBe('');
});
