import { describe, expect, it } from 'vitest';
import { withinRelistLimit } from './relist-limit.mts';

function nested(count: number): string[] {
  return Array.from({ length: count }, (_, index) => `dir${String(index)}/sub`);
}

describe('the folders relisted after a change', () => {
  it('keeps the outermost folders while there are few of them', () => {
    expect(withinRelistLimit(['b/c', 'b', 'a', 'a'])).toEqual(['a', 'b']);
  });

  it('lifts the deepest folders to their parents again until there are few enough', () => {
    const folders = [...nested(65), 'shallow'];

    expect(withinRelistLimit(folders)).toEqual(['.']);
  });

  it('lifts only the deepest folders and counts the root as the shallowest', () => {
    const folders = ['.', ...nested(65)];

    expect(withinRelistLimit(folders)).toEqual(['.']);
  });
});
