import { typedCaseProject } from '../../../test-support/projects/typed-ts-project.mts';
import { rule } from '../../../rules/collections/pipelines/no-wasted-collection-step.mts';

const header = [
  'export {};',
  'declare const ps: Promise<number>[];',
  'declare function load(): Promise<number>[];',
  'declare function copy(): number[];',
  'declare const later: Promise<number[]>;',
  'declare const other: { from(items: number[]): number[] };',
  '',
].join('\n');
type Errors = { messageId: string; data?: { what?: string; operator?: string } }[];
const { tester, typed } = typedCaseProject<Errors>({
  prefix: 'nitpicker-spread-edges-',
  lib: ['ES2023'],
  header,
});

const fresh = [{ messageId: 'uselessSpread', data: { what: 'an array that is already new' } }];
const awaited = 'await Promise.all(ps)';
const inAsync = (body: string) => `export async function f(list: number[]) { ${body} }`;
const fixes = (before: string, after: string) => ({
  ...typed(inAsync(before), fresh),
  output: `${header}${inAsync(after)}`,
});

tester.run('no-wasted-collection-step: copies of an awaited array in a bare slot', rule, {
  valid: [typed(inAsync('return [...(await later)];'))],
  invalid: [
    fixes(`const a = [...(${awaited})]; return a;`, `const a = ${awaited}; return a;`),
    fixes(
      `let a: number[]; a = [...(${awaited})]; return a;`,
      `let a: number[]; a = ${awaited}; return a;`,
    ),
    fixes(
      `return ps.map(async () => [...(${awaited})]);`,
      `return ps.map(async () => ${awaited});`,
    ),
    fixes(`return { a: [...(${awaited})] };`, `return { a: ${awaited} };`),
    fixes(`return [...(${awaited})].length;`, `return (${awaited}).length;`),
  ],
});

const falsy = (declared: string) => {
  const code = `${header}declare const x: ${declared}; export const r = { ...(x || {}) };`;
  return {
    ...typed(code.slice(header.length), [
      { messageId: 'fallbackInSpread', data: { operator: '||' } },
    ]),
    output: `${header}declare const x: ${declared}; export const r = { ...x };`,
  };
};

tester.run('no-wasted-collection-step: fallbacks of spreadable values', rule, {
  valid: [],
  invalid: [falsy('0n | { a: number }'), falsy("'' | 0 | false | { a: number }")],
});

const inGeneric = (body: string) =>
  `export function f<T extends number[]>(value: T) { return ${body}; }`;
const taken = [
  {
    messageId: 'uselessSpread',
    data: { what: 'an iterable that the receiver already takes' },
  },
];

tester.run('no-wasted-collection-step: spreads of calls and generics', rule, {
  valid: [],
  invalid: [
    {
      ...typed(inGeneric('new Set([...value])'), taken),
      output: `${header}${inGeneric('new Set(value)')}`,
    },
    {
      ...typed(inAsync('return new Set([...copy()]);'), taken),
      output: `${header}${inAsync('return new Set(copy());')}`,
    },
  ],
});
