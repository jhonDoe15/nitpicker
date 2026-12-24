import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { hashFiles } from '../hash.mts';

function hashOf(entries: readonly (readonly [string, string])[]): string {
  return hashFiles([], [], { root: '/project', closureOf: () => new Map(entries) });
}

describe('the hash of a set of files', () => {
  it('does not depend on the order the files were listed in', () => {
    const first = ['b.mts', 'two'] as const;
    const second = ['a.mts', 'one'] as const;

    expect(hashOf([first, second])).toBe(hashOf([second, first]));
    expect(hashOf([first, second])).toBe(
      createHash('sha256').update('a.mts\0one\0b.mts\0two\0').digest('hex'),
    );
  });
});
