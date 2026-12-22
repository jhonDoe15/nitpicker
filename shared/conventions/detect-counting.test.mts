import { expect, it } from 'vitest';
import { detectConventions } from './detect.mts';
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
