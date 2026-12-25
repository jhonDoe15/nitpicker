import { describe, expect, it } from 'vitest';
import { lazyTypeScriptApi } from '../../typescript-api/lazy-typescript-api.mts';
import { unusedDeclarationDeclined } from './fix-guards.mts';

const ts = lazyTypeScriptApi();
const MARK = '«unused»';

function declined(source: string): boolean {
  const position = source.indexOf(MARK);
  const text = source.replace(MARK, 'unused');
  const file = ts.createSourceFile('a.ts', text, ts.ScriptTarget.Latest, true);
  return unusedDeclarationDeclined(file, { position, edits: [] });
}

function declinedRemoval(source: string): boolean {
  const file = ts.createSourceFile('a.ts', source, ts.ScriptTarget.Latest, true);
  const edit = { start: 0, end: source.length, text: '' };
  return unusedDeclarationDeclined(file, { position: 0, edits: [edit] });
}

describe('unusedDeclarationDeclined for a parameter', () => {
  it.each([
    'class A { run(«unused»: number) {} }',
    'class A { constructor(«unused»: number) {} }',
    'class A { set value(«unused»: number) {} }',
    'export function run(«unused»: number) {}',
    'function run(«unused»: number) {}\nexport { run };',
    'function run(«unused»: number) {}\nexport { run as start };',
    'function run(«unused»: number) {}\nexport default run;',
    'export default («unused»: number) => 0;',
    'export const run = («unused»: number) => 0;',
    'const run = («unused»: number) => 0;\nexport { run };',
  ])('keeps the public signature of %j', (source) => {
    expect(declined(source)).toBe(true);
  });

  it.each([
    'class A { private run(«unused»: number) {} }',
    'function run(«unused»: number) {}',
    'function run(«unused»: number) {}\nexport * from "./other";',
    'function run(«unused»: number) {}\nexport { run } from "./other";',
    'function run(«unused»: number) {}\nexport * as run from "./other";',
    'function run(«unused»: number) {}\nexport default 1;',
    'function run(«unused»: number) {}\nexport default other;',
    'const run = («unused»: number) => 0;',
    'go((«unused»: number) => 0);',
  ])('lets the private signature of %j change', (source) => {
    expect(declined(source)).toBe(false);
  });
});

describe('unusedDeclarationDeclined for a removal', () => {
  it.each([
    'go();',
    'new Thing();',
    'await next;',
    'tag`text`;',
    'delete a.b;',
    'count = 1;',
    'count ??= 1;',
    'count++;',
    '--count;',
  ])('keeps %s, which has an effect', (source) => {
    expect(declinedRemoval(source)).toBe(true);
  });

  it.each(['count;', '-count;', '!count;', 'a + b;', 'const run = () => go();'])(
    'removes %s',
    (source) => {
      expect(declinedRemoval(source)).toBe(false);
    },
  );
});
