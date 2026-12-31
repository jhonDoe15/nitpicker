import ts from 'typescript';
import { describe, expect, it } from 'vitest';
import { referenceMembers } from './references.mts';

function compareStrings(left: string, right: string): number {
  return left < right ? -1 : 1;
}

function parse(text: string, fileName = 'a.tsx'): ts.SourceFile {
  return ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true);
}

describe('referenced names', () => {
  it('count reads, calls, types, JSX tags and shorthand properties', () => {
    const file = parse(
      'const a = b + c(); type T = D; const e = <F g={h} />; const i = { j }; k.l.m;',
    );

    expect([...referenceMembers([file]).keys()].toSorted(compareStrings)).toEqual([
      'D',
      'F',
      'b',
      'c',
      'h',
      'j',
      'k',
    ]);
  });

  it('leave out declarations, property names, qualified names, labels and import or export names', () => {
    const file = parse(
      [
        "import { x as y } from 'm';",
        'export { y as z };',
        'export default y;',
        'const { p: q } = o;',
        'const obj = { key: 1, method() {} };',
        'type U = Ns.Inner;',
        'outer: for (const n of []) { break outer; }',
      ].join('\n'),
    );

    expect([...referenceMembers([file]).keys()].toSorted(compareStrings)).toEqual(['Ns', 'o']);
  });

  it('list the members of a name that is only ever read through member access', () => {
    const file = parse(
      [
        'api.handle(); api?.other; api["quoted"]; type T = api.Shape;',
        'use(whole); whole.part;',
        'const { x } = spread; spread.y;',
      ].join('\n'),
    );

    expect(referenceMembers([file])).toEqual(
      new Map([
        ['api', ['Shape', 'handle', 'other', 'quoted']],
        ['use', undefined],
        ['whole', undefined],
        ['spread', undefined],
      ]),
    );
  });
});
