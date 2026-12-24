import { describe, expect, it } from 'vitest';
import { importEdit, sourceOf, unusedImport } from './java-source.mts';

function applied(text: string, fqn: string): string {
  const { start, end, text: added } = importEdit(sourceOf('A.java', text), fqn);
  return `${text.slice(0, start)}${added}${text.slice(end)}`;
}

describe('sourceOf', () => {
  it('names no package for a file of the default package', () => {
    expect(sourceOf('A.java', 'class A {}\n').packageName).toBe('');
  });
});

describe('importEdit', () => {
  it.each([
    [
      'before the first import that sorts after it',
      'package p;\n\nimport b.B;\n\nclass A {}\n',
      'package p;\n\nimport a.A;\nimport b.B;\n\nclass A {}\n',
    ],
    [
      'after the last import when none sorts after it',
      'package p;\n\nimport Z.Z;\n\nclass A {}\n',
      'package p;\n\nimport Z.Z;\nimport a.A;\n\nclass A {}\n',
    ],
    [
      'after the package of a file without imports',
      'package p;\n\nclass A {}\n',
      'package p;\n\nimport a.A;\n\nclass A {}\n',
    ],
    ['at the top of a file without a package', 'class A {}\n', 'import a.A;\n\nclass A {}\n'],
  ])('writes the import %s', (_case, text, expected) => {
    expect(applied(text, 'a.A')).toBe(expected);
  });
});

describe('unusedImport', () => {
  const header = 'import p.Old;\n\n';

  it.each([
    ['every use in the code is removed', 'class A {\n  Old a;\n}\n', 1, header.slice(0, -1)],
    ['a use stays', 'class A {\n  Old a;\n  Old b;\n}\n', 1, undefined],
    [
      'a doc comment still names it',
      'class A {\n  /** {@link Old} */\n  Old a;\n}\n',
      1,
      undefined,
    ],
  ])('tells whether the import can go when %s', (_case, body, removed, expected) => {
    const source = sourceOf('A.java', header + body);
    const edit = unusedImport(source, 'Old', removed);

    expect(edit === undefined ? undefined : source.text.slice(edit.start, edit.end)).toBe(expected);
  });

  it('has nothing to remove for a class that is not imported', () => {
    expect(unusedImport(sourceOf('A.java', 'class A {}\n'), 'Old', 0)).toBeUndefined();
  });
});
