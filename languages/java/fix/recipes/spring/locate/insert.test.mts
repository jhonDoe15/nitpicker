import { describe, expect, it } from 'vitest';
import { openInViewInsertion } from './insert-locate.mts';
import { lineAt, lineTable } from './lines.mts';
import { propertyAt } from './properties-locate.mts';
import type { FileKind } from './locate-types.mts';
import { withEmptiedParents } from './yaml-prune.mts';
import { parentLine, yamlAt } from './yaml-locate.mts';

function inserted(kind: FileKind, text: string, firstEntryLine?: number): string | undefined {
  const table = lineTable(text);
  const found = openInViewInsertion({ table, kind, text, firstEntryLine });
  return found === undefined
    ? undefined
    : text.slice(0, found.start) + found.text + text.slice(found.end);
}

describe('openInViewInsertion', () => {
  it.each([
    ['an empty properties file', 'properties', '', 'spring.jpa.open-in-view=false\n'],
    ['a line without a break', 'properties', 'a=1', 'a=1\nspring.jpa.open-in-view=false'],
    ['a childless spring key', 'yaml', 'spring:', 'spring:\n  jpa:\n    open-in-view: false'],
    [
      'a childless jpa key',
      'yaml',
      'spring:\n  jpa:\nx: 1\n',
      'spring:\n  jpa:\n    open-in-view: false\nx: 1\n',
    ],
  ] as const)('completes %s', (_case, kind, text, expected) => {
    expect(inserted(kind, text)).toBe(expected);
  });

  it('writes into the document of the first entry', () => {
    expect(inserted('yaml', 'a: 1\n---\nb: 2\n---\nc: 3\n', 3)).toBe(
      'a: 1\n---\nb: 2\nspring:\n  jpa:\n    open-in-view: false\n---\nc: 3\n',
    );
  });

  it('has no place in a document without content', () => {
    expect(inserted('yaml', '\n')).toBeUndefined();
  });
});

describe('the lines of a configuration file', () => {
  it('refuses a line that the file does not have', () => {
    expect(() => lineAt(lineTable('a'), 3)).toThrow('no line at index 3');
    expect(propertyAt(lineTable('a=1'), 3, { key: 'a' })).toBeUndefined();
    expect(yamlAt(lineTable('a: 1'), 3, { key: 'a', value: '1', list: false })).toBeUndefined();
  });

  it('ends a value that is still continued at the end of the file', () => {
    expect(propertyAt(lineTable('a=1\\'), 1, { key: 'a' })?.last).toBe(0);
  });

  it.each([
    ['a quoted key', '"a": 1\n', '1', true],
    ['a quoted key that never closes', "'a: 1\n", '1', false],
    ['an unclosed flow list', 'a: [1\n', '1', false],
    ['an unclosed quoted value', 'a: "1\n', '1', false],
  ])('reads %s', (_case, text, value, found) => {
    const located = yamlAt(lineTable(text), 1, { key: 'a', value, list: false });

    expect(located !== undefined).toBe(found);
  });

  it('gives a line behind a document mark no parent from before it', () => {
    expect(parentLine(lineTable('a:\n---\n  b: 1\n'), 2)).toBeUndefined();
  });

  it('empties no parent that holds no key of its own or is already removed', () => {
    const table = lineTable('a: 1\n  b: 2\nc:\n  d: 3\n');

    expect([...withEmptiedParents(table, new Map([[1, 'x']])).keys()]).toEqual([1]);
    expect([
      ...withEmptiedParents(
        table,
        new Map([
          [3, 'x'],
          [2, 'y'],
        ]),
      ).keys(),
    ]).toEqual([3, 2]);
  });
});
