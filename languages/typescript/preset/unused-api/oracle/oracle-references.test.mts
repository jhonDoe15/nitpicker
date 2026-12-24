import { describe, expect, it } from 'vitest';
import { withJavascriptOracle } from '../../../../../shared/engine/notices/javascript-oracle.mts';
import { analyzeFiles, summarize } from '../test-support/project.mts';

function ruleSymbols(files: Readonly<Record<string, string>>, preset?: string): string[] {
  const options = preset === undefined ? {} : { policy: { preset } };
  return summarize(withJavascriptOracle(() => analyzeFiles(files, options))).map((line) =>
    line.replace(/ src\/\S+/u, ''),
  );
}

const CARD = `export function Card(props: { a?: string; b?: string; children?: unknown }) {
  return <i>{props.a}</i>;
}
`;

const FACTORY_USE = `import { createElement } from 'react';
import { Card } from './card';
declare const rest: [];
`;

describe('element factory calls read by the compiler', () => {
  it.each([
    ['no props', 'createElement(Card);', ['Card.a', 'Card.b', 'Card.children']],
    ['null props and a child', "createElement(Card, null, 'x');", ['Card.a', 'Card.b']],
    ['spread arguments', 'createElement(Card, ...rest);', []],
    ['a tag name', "createElement('div', { a: 'x' });\ncreateElement();", []],
  ])('counts %s', (_name, call, unused) => {
    const found = ruleSymbols({ 'src/card.tsx': CARD, 'src/use.tsx': `${FACTORY_USE}${call}\n` });

    expect(found.map((line) => line.replace('unused-prop ', ''))).toEqual(unused);
  });
});

const RUN = `type Options = { a?: number; b?: number };
export function run(task: string, options?: Options) { return [task, options]; }
`;

const calls = (body: string) =>
  `import { run } from './run';\nimport * as space from './run';\ndeclare const rest: [string];\n${body}`;

describe('calls of a function read by the compiler', () => {
  it.each([
    ['a spread before the options', 'run(...rest, { a: 1 });', []],
    ['no options', "run('x');", ['run.a', 'run.b']],
    ['a callee that is no name', "(run('x'), [run][0])('y', { a: 1 });", []],
    ['a namespace passed on', 'run("x", { a: 1 });\nconsole.log(space);', []],
    ['an element access', "const table = { run };\ntable['run']('x');", []],
  ])('counts %s', (_name, body, unused) => {
    const found = ruleSymbols({ 'src/run.ts': RUN, 'src/use.ts': calls(body) });

    expect(found).toEqual(unused.map((name) => `unused-option ${name}`));
  });

  it.each([
    ['a template that is not relative', 'import(`pkg/${name}`);'],
    ['a glob without a pattern', 'import.meta.glob();'],
    ['a glob of a variable', 'import.meta.glob(name);'],
    ['a glob of a list', "import.meta.glob(['./nothing/*', name]);"],
    ['a dynamic import of nothing', "import('./nothing');"],
    ['an unresolved namespace', "import * as gone from './gone';\nconsole.log(gone);"],
  ])('keeps judging next to %s', (_name, load) => {
    const found = ruleSymbols({
      'src/run.ts': RUN,
      'src/use.ts': `declare const name: string;\n${load}\nimport { run } from './run';\nrun('x', { a: 1 });\n`,
    });

    expect(found).toEqual(['unused-option run.b']);
  });

  it.each([
    ['a template under the folder', 'import(`./${name}`);'],
    ['a glob that matches', "import.meta.glob('./r*.ts');"],
    [
      'a re-export through a namespace',
      "import * as barrel from './barrel';\nconsole.log(barrel);",
    ],
  ])('leaves alone what %s loads', (_name, load) => {
    const found = ruleSymbols({
      'src/run.ts': RUN,
      'src/barrel.ts': "export { run } from './run';\nexport const other = 1;\n",
      'src/use.ts': `declare const name: string;\n${load}\nimport { run } from './run';\nrun('x', { a: 1 });\n`,
    });

    expect(found).toEqual([]);
  });
});

describe('components and wrappers read by the compiler', () => {
  it('counts a direct call of a component as passing everything, and a wrapper alias', () => {
    const found = ruleSymbols({
      'src/card.tsx': CARD,
      'src/wrapped.tsx': [
        "import { memo } from 'react';",
        "import { Card } from './card';",
        'export default memo(Card);',
        'export const { x } = window as never;',
        'export const Inline = memo(() => null);',
        'export const Twice = memo(Unknown);',
        'register(memo(Card));',
      ].join('\n'),
      'src/use.tsx': "import { Card } from './card';\nCard({});\n",
    });

    expect(found).toEqual([]);
  });

  it('skips a component without props, a type parameter and shared or qualified types', () => {
    const found = ruleSymbols({
      'src/types.ts': [
        'export interface Shared { s?: number }',
        'export interface Twice { t?: number }',
        'export namespace space { export type Options = { q?: number } }',
      ].join('\n'),
      'src/a.ts': [
        "import type { Shared, space } from './types';",
        "import type * as types from './types';",
        'export interface Wide extends Shared {}',
        'export class Other implements types.Twice {}',
        'export function one(options: Shared) { return options; }',
        'export function two<T extends object>(options: T) { return options; }',
        'export function three(options: space.Options, more?: Missing.Shared) { return options; }',
      ].join('\n'),
      'src/card.tsx': 'export function Plain() { return null; }\nexport const a = <Plain />;\n',
      'src/use.ts': "import { one, two, three } from './a';\none({});\ntwo({});\nthree({});\n",
    });

    expect(found).toEqual(['unused-option three.q']);
  });

  it('keeps the declaration that comes first of a member declared in two files', () => {
    const found = ruleSymbols({
      'src/a.ts': 'export type A = { both?: number };\n',
      'src/b.ts': 'export type B = { both?: string };\n',
      'src/c.ts': [
        "import type { A } from './a';",
        "import type { B } from './b';",
        'export function run(options: B | A) { return options; }',
      ].join('\n'),
      'src/use.ts': "import { run } from './c';\nrun({});\n",
    });

    expect(found).toEqual(['unused-option run.both']);
  });

  it('reads the destructured options of a JavaScript component', () => {
    const found = ruleSymbols(
      {
        'src/run.js': 'export function run({ a, b }) { return [a, b]; }\n',
        'src/use.js': "import { run } from './run.js';\nrun({ a: 1 });\n",
      },
      'javascript',
    );

    expect(found).toEqual(['unused-option run.b']);
  });
});
