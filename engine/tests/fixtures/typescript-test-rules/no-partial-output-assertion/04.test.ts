import assert from 'node:assert';
import { expect, it } from 'vitest';

it('checks membership in a list', () => {
  expect(['a', 'b']).toContain('a');
  expect(rules.map((rule) => rule.id)).toContain('some-id');
  const ids = Object.keys(table);
  expect(ids).toContain('some-id');
  expect(Array.from(seen)).to.include('some-id');
  assert.include([first, second], 'some-id');
  assert.ok(items.filter(Boolean).includes('some-id'));
});

it('checks a list declared by its type', (all: readonly string[], some: Array<string>) => {
  expect(all).toContain('some-id');
  expect(some).toContain('some-id');
});

it('still reports a fragment of a text', (ids: string) => {
  expect(ids).toContain('some-id');
  expect(output.split('\n')).toContain('some-id');
  expect(render()).to.include('some-id');
  assert.ok(output.includes('some-id'));
});

it('reads more array shapes', (...rest) => {
  expect(rest).toContain('some-id');
  expect(rules?.map(String)).toContain('some-id');
});

it('reads array types that may be absent', (all?: Readonly<string[]> | null) => {
  expect(all).toContain('some-id');
});

it('still reports the lines of a text', (either: string | string[]) => {
  expect(either).toContain('some-id');
  expect(output.split('\n').filter(Boolean)).toContain('some-id');
  const parts = output.split(',');
  expect(parts.map(trim).sort()).toContain('some-id');
  expect(constructor.from(seen)).toContain('some-id');
});
