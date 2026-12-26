import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { applyExamples, EXAMPLE_BLOCKS } from './render.mts';

const root = path.resolve(import.meta.dirname, '../..');
const read = (file: string): string => readFileSync(path.join(root, file), 'utf8');
const markers = (text: string): string[] =>
  [...text.matchAll(/<!-- example:(?<name>[a-z-]+) -->/gu)].map(
    (match) => match.groups?.['name'] ?? '',
  );

const linksTo = (text: string): string[] =>
  [...text.matchAll(/\]\((?<target>[^)]*examples\.md(?:#[\w-]+)?)\)/gu)].map(
    (match) => match.groups?.['target'] ?? '',
  );

describe('the output blocks of the documentation', () => {
  it('match what the console renderer prints', () => {
    const text = read('docs/examples.md');
    expect(applyExamples(text), 'run npm run gen:checks to update docs/examples.md').toBe(text);
  });

  it('shows the failing sample by file and function, with one line for each finding', () => {
    const sample = EXAMPLE_BLOCKS['typescript-failing']?.text ?? '';
    expect(sample.split('\n').filter((line) => line.includes('by area:'))).toEqual([
      '  by area: lint 3 · mutation 1',
    ]);
    expect(sample.match(/^ +line \d+: /gmu)).toHaveLength(4);
  });

  it('renders every marker, so none is left unmatched', () => {
    const text = read('docs/examples.md');
    const rendered = text.match(/<!-- example:[a-z-]+ -->\n{1,2}```console\n\$ npx nitpicker/gu);
    expect(rendered).toHaveLength(markers(text).length);
  });

  it('uses every rendered block in the examples page', () => {
    expect(markers(read('docs/examples.md')).toSorted()).toEqual(
      Object.keys(EXAMPLE_BLOCKS).toSorted(),
    );
  });

  it('quotes the real message in the README example', () => {
    const message =
      /This runs (?:\{\{callee\}\}|`database\.findCustomer\(\)`) once per item of a loop(?=\n|, one query)/g;
    const rule = read('engine/src/typescript/rules/io_loops/advice.rs');

    expect(new Set(rule.match(message))).toEqual(
      new Set(['This runs {{callee}} once per item of a loop']),
    );
    expect(read('README.md').match(message)).toEqual([
      'This runs `database.findCustomer()` once per item of a loop',
    ]);
  });

  it('links the examples page from the README and the usage guide', () => {
    expect(linksTo(read('README.md'))).toEqual(['docs/examples.md#what-it-catches']);
    expect(linksTo(read('docs/usage.md'))).toEqual(['examples.md']);
  });
});

describe('a marker without a block', () => {
  it('is refused', () => {
    const text = '<!-- example:missing -->\n```console\n$ npx nitpicker\n```';

    expect(() => applyExamples(text)).toThrow('Unknown example block missing');
  });
});
