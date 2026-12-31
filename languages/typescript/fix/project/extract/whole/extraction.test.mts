import { describe, expect, it } from 'vitest';
import { typescriptApi } from '../../../../adapters/typed/typescript-program.mts';
import { memoryExtract } from '../../test-support/program-project.mts';
import { descendants } from '../syntax.mts';
import { wholeExtraction } from './extraction.mts';
import { wholeStrategy } from './near-duplicate-extract.mts';

function extracted(first: string, second: string, engineHoles = 0) {
  const source = `declare const use: any;\nexport ${first}\nexport ${second}\n`;
  const { env, units } = memoryExtract(source);
  const result = wholeExtraction({ units, label: 'sum', engineHoles }, env);
  return result.declined ?? result.edits.map(({ text }) => text);
}

function pairOf(head: (name: string) => string, body: string) {
  return [`${head('a')} ${body}`, `${head('b')} ${body}`] as const;
}

const ts = typescriptApi();

function arrowsIn(source: string) {
  const { env } = memoryExtract(`${source}\nfunction one() {}\nfunction two() {}\n`);
  const [first, second] = descendants(env.sourceFile).filter((node) => ts.isArrowFunction(node));
  if (first === undefined || second === undefined) {
    throw new TypeError('The source needs two arrow functions');
  }
  const units = [first, second] as const;
  return { env, units };
}

describe('wholeStrategy.inputOf', () => {
  it('counts no parameters for a finding without any', () => {
    const { units } = memoryExtract('function a() {}\nfunction b() {}\n');
    const match = { file: 'src/a.ts', name: 'a', start: 1, end: 1, side: 'left' };
    const input = wholeStrategy.inputOf(
      {
        pair: [match, match],
        finding: { verdict: 'same' },
        reported: { tool: 'structure', rule: 'near-duplicate', path: 'src/a.ts', line: 1 },
        first: match,
        second: match,
      },
      {
        matches: [],
        notes: [],
        units: [{ ...match, tokens: 1, final: true, tree: { kind: 'Root', children: [] } }],
        nodes: [units[0]],
      },
    );
    expect(input).toEqual({ units: [units[0], units[0]], label: 'a', engineHoles: 0 });
  });
});

describe('wholeExtraction', () => {
  it('leaves a parameter bare when the copies give it types of their own', () => {
    const { env, units } = arrowsIn(
      [
        'declare const use: any;',
        'export const a: (x: number) => void = (x) => {\n  use(x);\n};',
        'export const b: (x: string) => void = (x) => {\n  use(x);\n};',
      ].join('\n'),
    );
    const result = wholeExtraction({ units, label: 'sum', engineHoles: 0 }, env);
    expect(result.edits?.at(-1)?.text).toBe('\n\nfunction sharedSum(x) {\n  use(x);\n}');
  });

  it('returns nothing from a helper of copies that return nothing', () => {
    const copies = pairOf((name) => `function ${name}(x, y: number)`, '{\n  use(x, y);\n}');
    expect(extracted(...copies)).toEqual([
      '{\n  sharedSum(x, y);\n}',
      '{\n  sharedSum(x, y);\n}',
      '\n\nfunction sharedSum(x: any, y: number) {\n  use(x, y);\n}',
    ]);
  });

  it('returns the promise of async copies that return nothing', () => {
    const copies = pairOf((name) => `async function ${name}()`, '{\n  await use();\n}');
    expect(extracted(...copies)).toEqual([
      '{\n  return sharedSum();\n}',
      '{\n  return sharedSum();\n}',
      '\n\nasync function sharedSum() {\n  await use();\n}',
    ]);
  });

  it.each([
    [
      'one copy annotates a parameter the other leaves bare',
      ['function a(x: number) { use(x); }', 'function b(x) { use(x); }'],
      0,
      'the copies are shaped differently',
    ],
    [
      'the differing values are not the ones the rule found',
      ['function a() { use(1); }', 'function b() { use(2); }'],
      0,
      'the differing values do not match the ones the rule found',
    ],
  ] as const)('declines when %s', (_name, [first, second], holes, problem) => {
    expect(extracted(first, second, holes)).toBe(problem);
  });
});
