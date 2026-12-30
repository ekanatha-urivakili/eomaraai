import { expect, test } from 'vitest';
import { fileName, firstTheme, postText, removedThemes, shownThemes } from './library';
import { THEME_LIST } from './themes';
import type { Slide } from './types';

test('a removed theme leaves the list, unless it is in use, and one theme always stays', () => {
  expect(shownThemes(['minimal']).map((t) => t.id)).not.toContain('minimal');
  expect(shownThemes(['minimal'], 'minimal').map((t) => t.id)).toContain('minimal');
  expect(shownThemes(THEME_LIST.map((t) => t.id))).toHaveLength(1);
  expect(firstTheme(['editorial'])).toBe(THEME_LIST[1]!.id);
  expect(removedThemes(undefined)).toEqual([]);
  expect(removedThemes(['swiss', 4, null])).toEqual(['swiss']);
});

test('the post text holds what each kind of slide shows', () => {
  const slides: Slide[] = [
    { id: '1', layout: 'cover_hook', title: 'Tea', lines: ['Better at home', ' '] },
    { id: '2', layout: 'big_stat', title: '', stat: '87%', lines: ['drink it'] },
    { id: '3', layout: 'comparison_split', title: 'Then', lines: ['not shown'], leftTitle: 'Before', leftLines: ['bags'], rightTitle: 'After', rightLines: ['leaves'] },
  ];
  expect(postText(slides)).toBe('Tea\nBetter at home\n\n87%\ndrink it\n\nThen\nBefore\n- bags\nAfter\n- leaves');
});

test('a file gets a safe name in any script', () => {
  expect(fileName('5 Habits: ../Tea & Rust!')).toBe('5-habits-tea-rust');
  expect(fileName('お茶の時間')).toBe('お茶の時間');
  expect(fileName('!!!')).toBe('carousel');
});
