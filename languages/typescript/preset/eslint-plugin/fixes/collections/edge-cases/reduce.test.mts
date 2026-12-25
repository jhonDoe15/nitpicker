import { fixCases, typedCaseProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule as noConcat } from '../../../rules/collections/no-accumulator-concat.mts';
import { rule as noSpread } from '../../../rules/collections/no-accumulating-spread.mts';

const header = [
  'type Row = { id: string; tags: string[] };',
  'declare function use(value: unknown): void;',
  'declare const merge: (acc: string[], r: Row) => string[];',
  '',
].join('\n');
const project = () =>
  typedCaseProject<{ messageId: string }[]>({
    prefix: 'nitpicker-reduce-edges-',
    lib: ['ES2022'],
    header,
  });
const { tester, typed } = project();
const fn = (body: string) => `export const a = (rows: Row[]) => ${body};`;

const concat = fixCases({ typed, header, errors: [{ messageId: 'concat' }] });
const spread = fixCases({ typed, header, errors: [{ messageId: 'reduceArray' }] });
const object = fixCases({ typed, header, errors: [{ messageId: 'reduceObject' }] });

tester.run('no-accumulator-concat: concat reducers that keep their shape', noConcat, {
  valid: [],
  invalid: [
    concat.declines(fn('rows.reduce((acc, r) => (use(r), acc.concat(r.tags)), [])')),
    concat.declines(fn('rows.reduce((acc, r) => acc.concat(r.tags), [])?.length')),
    concat.fixes(
      fn('use(rows.reduce((acc, r) => acc.concat(r.tags), []))?.toString()'),
      fn('use(rows.flatMap((r) => r.tags))?.toString()'),
    ),
    concat.fixes(
      fn('use(rows.reduce((acc, r) => acc.concat(r.tags), []))'),
      fn('use(rows.flatMap((r) => r.tags))'),
    ),
  ],
});

tester.run('no-accumulating-spread: reducers without a callback', noSpread, {
  valid: [],
  invalid: [
    spread.declines(
      fn('rows.reduce((acc: string[], r) => [...acc, r.id], [] as string[])?.length'),
    ),
  ],
});

tester.run('no-accumulating-spread: object spread reducers that keep their shape', noSpread, {
  valid: [],
  invalid: [
    object.declines(fn('rows.reduce((acc, r) => ({ ...acc, get [r.id]() { return 1; } }), {})')),
    object.declines(fn('rows.reduce((acc, r) => ({ ...acc, [r.id]() { return 1; } }), {})')),
  ],
});
