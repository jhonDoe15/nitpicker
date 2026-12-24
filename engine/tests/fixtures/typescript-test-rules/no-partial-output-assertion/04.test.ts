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
