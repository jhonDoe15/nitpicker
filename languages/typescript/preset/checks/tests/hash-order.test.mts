import { createHash } from 'node:crypto';
import { describe, expect, it } from 'vitest';
import { hashFiles } from '../hash.mts';

function sha256(text: string): string {
  return createHash('sha256').update(text).digest('hex');
}

function hashOf(entries: readonly (readonly [string, string])[]): string {
  return hashFiles([], [], { root: '/project', closureOf: () => new Map(entries) });
}

describe('the hash of a set of files', () => {
  it('does not depend on the order the files were listed in', () => {
    const first = ['b.mts', 'two'] as const;
    const second = ['a.mts', 'one'] as const;

    expect(hashOf([first, second])).toBe(hashOf([second, first]));
    expect(hashOf([first, second])).toBe(
      sha256(`a.mts\0${sha256('one')}\0b.mts\0${sha256('two')}\0`),
    );
  });
});
