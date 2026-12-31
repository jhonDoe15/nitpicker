import { describe, expect, it } from 'vitest';
import { detectConventions } from './detect.mts';
import { followedHelpers } from './evidence/followed-calls.mts';
import { ignoredChoiceNote, validateConventions } from './settings.mts';
import type { Convention } from './convention-types.mts';

const choice: Convention = {
  id: 'demo.choice',
  label: 'Demo choice',
  options: ['a', 'b'],
  fallback: 'a',
  files: ['**/*.demo'],
  measure: () => 'b',
};

function sourceOf(files: Record<string, string | undefined>) {
  return {
    paths: () => Object.keys(files),
    readMany: (paths: readonly string[]) =>
      new Map(paths.map((file): [string, string | undefined] => [file, files[file]])),
  };
}

it('counts nothing for a file whose text cannot be read', () => {
  const result = detectConventions({
    definitions: [choice],
    source: sourceOf({ 'a.demo': undefined, 'b.demo': undefined }),
  });

  expect(result['demo.choice']).toEqual({
    choice: 'a',
    source: 'default',
    counts: { a: 0, b: 0 },
    files: 2,
  });
});

it('starts a convention of another kind than a choice with no counts', () => {
  const other: Convention = {
    id: 'demo.other',
    label: 'Other',
    kind: 'other',
    files: ['**/*.demo'],
    measure: () => 'x',
  };
  const result = detectConventions({
    definitions: [other],
    source: sourceOf({ 'a.demo': 'text' }),
  });

  expect(result['demo.other']).toEqual({
    choice: undefined,
    source: 'default',
    counts: {},
    files: 1,
  });
});

it('refuses to measure conventions without a source', () => {
  expect(() => detectConventions({ definitions: [choice], source: undefined })).toThrow(
    new TypeError('detectConventions needs a source to measure conventions'),
  );
});

it('chooses no name without a minimum file count', () => {
  const names: Convention = {
    id: 'demo.names',
    label: 'Names',
    kind: 'names',
    fallback: 'a',
    files: ['**/*.demo'],
    measure: () => ['f'],
  };
  const result = detectConventions({
    definitions: [names],
    source: sourceOf({ 'a.demo': 'x' }),
  });

  expect(result['demo.names']).toEqual({
    choice: 'a',
    source: 'default',
    counts: { f: 1 },
    files: 1,
  });
});

it('follows no helper without a minimum file count', () => {
  expect(followedHelpers({ 'use:f': 9, 'def:f': 1 }, {})).toEqual([]);
});

it('names the listed options, or none, of an ignored or refused choice', () => {
  const sized: Convention = {
    id: 'demo.choice',
    label: 'Demo choice',
    files: ['**/*.demo'],
    options: [],
    valuePattern: /^\d+$/u,
  };

  expect(ignoredChoiceNote(choice, { choice: 'z', from: 'here' })).toBe(
    'Ignoring the demo choice of z from here: it must be "a", "b"',
  );
  expect(ignoredChoiceNote(sized, { choice: 'z', from: 'here' })).toBe(
    'Ignoring the demo choice of z from here: it must be ',
  );
  expect(() => {
    validateConventions({ 'demo.choice': 'z' }, [sized]);
  }).toThrow('"conventions.demo.choice" must be one of: , or another number of ');
});

describe('a choice of a convention that declares no option', () => {
  const unlisted = {
    id: 'demo.unlisted',
    label: 'Demo unlisted',
    kind: 'other',
    fallback: 'a',
    files: ['**/*.demo'],
  };

  it('is refused with an empty list of allowed options', () => {
    expect(() => {
      validateConventions({ [unlisted.id]: 'a' }, [unlisted]);
    }).toThrow('"conventions.demo.unlisted" must be one of: ');
    expect(ignoredChoiceNote(unlisted, { choice: 'b', from: 'the project' })).toBe(
      'Ignoring the demo unlisted of b from the project: it must be ',
    );
  });
});

it('takes the mixed choice below the minimum share, whichever form leads by a little', () => {
  const forms: Convention = {
    ...choice,
    minShare: 0.75,
    mixed: 'b',
    measure: (_text, file) => file.slice(0, 1),
  };
  const ruling = (first: number, second: number) => {
    const files = Array.from({ length: first + second }, (_, index): [string, string] => [
      `${index < first ? 'a' : 'b'}${String(index)}.demo`,
      'text',
    ]);
    const entry = detectConventions({
      definitions: [forms],
      source: sourceOf(Object.fromEntries(files)),
    })['demo.choice'];
    return `${String(entry?.choice)} by ${String(entry?.source)}`;
  };

  expect([ruling(9, 11), ruling(10, 10), ruling(11, 9), ruling(14, 6), ruling(15, 5)]).toEqual([
    'b by majority',
    'b by mixed',
    'b by mixed',
    'b by mixed',
    'a by majority',
  ]);
  expect(ruling(0, 0)).toBe('a by default');
});
