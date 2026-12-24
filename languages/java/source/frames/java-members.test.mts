import { describe, expect, it } from 'vitest';
import { javaOutline, placeAt } from './java-members.mts';
import { frameOperations } from './member-frames.mts';

const outline = (text: string) =>
  javaOutline(text).map(({ name, kind, members }) => ({
    name,
    kind,
    members: members.map((member) => [member.kind, member.name]),
  }));

describe('javaOutline', () => {
  it('outlines a type declared inside a method body', () => {
    const text = 'class A { void run() { record Pair(int left) {} if (x) { class Deep {} } } }';

    expect(outline(text).map(({ name, kind }) => [name, kind])).toEqual([
      ['A', 'class'],
      ['Pair', 'record'],
      ['Deep', 'class'],
    ]);
  });

  it('outlines an anonymous class created inside a method body', () => {
    const text = 'class A { void run() { use(new Runnable() { public void run() {} }); } }';

    expect(outline(text)[1]).toEqual({
      name: '',
      kind: 'anonymous',
      members: [['method', 'run']],
    });
  });

  it('reads a top-level brace with no type header as an unnamed class', () => {
    expect(outline('{ int x; }')).toEqual([{ name: '', kind: 'class', members: [['field', 'x']] }]);
  });

  it('ignores a stray semicolon between members', () => {
    expect(outline('class A { ; int x; ; }')).toEqual([
      { name: 'A', kind: 'class', members: [['field', 'x']] },
    ]);
  });

  it('ignores a closing brace that opens nothing', () => {
    expect(outline('} class A {}')).toEqual([{ name: 'A', kind: 'class', members: [] }]);
  });

  it('places an offset inside a type that is never closed', () => {
    const types = javaOutline('class A { int x;');

    expect(placeAt(types, 14)?.type.name).toBe('A');
  });
});

describe('frameOperations', () => {
  const frame = () => ({ memberStart: 0, parentheses: 0, equals: -1, braces: 0 });

  it('leaves no frame behind when the outermost brace closes', () => {
    const frames = [frame()];

    frameOperations().leaveBrace(frames, frames[0] ?? frame(), 4);

    expect(frames).toEqual([]);
  });

  it('drops a token that arrives outside every frame', () => {
    const seen: number[] = [];

    frameOperations().dispatchToken({
      state: seen,
      frame: undefined,
      handler: (state: number[], _frame, offset) => {
        state.push(offset);
      },
      token: ';',
      offset: 3,
    });

    expect(seen).toEqual([]);
  });
});
