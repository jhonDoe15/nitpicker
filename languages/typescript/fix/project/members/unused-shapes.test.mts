import { describe, expect, it } from 'vitest';
import { useFixtureProjects } from '../test-support/fixture-project.mts';
import { unusedOptionRecipe as recipe } from './unused-members.mts';

const projects = useFixtureProjects();
const rule = 'structure/unused-option';
const CHANGED = ['src/run.ts'];
const USE = "import { run } from './run.js';\nrun({ retries: 2 });\n";
const TYPE = 'export type Options = { retries?: number; verbose?: boolean };\n';
const KEPT_TYPE = 'export type Options = { retries?: number; };\n';

function fix(run: string, use = USE): ReturnType<typeof projects.fix> {
  return projects.fix({ 'src/run.ts': run, 'src/use.ts': use }, { recipe, rule, changed: CHANGED });
}

describe('unusedOptionRecipe on each shape of function', () => {
  it.each([
    ['an arrow function', 'export const run = ({ retries }: Options) => retries;\n'],
    [
      'a function expression',
      'export const run = function ({ retries }: Options) {\n  return retries;\n};\n',
    ],
  ])('removes the member read by %s', (_shape, body) => {
    expect(fix(`${TYPE}${body}`).tree['src/run.ts']).toBe(`${KEPT_TYPE}${body}`);
  });

  it('removes a member whose quoted name holds a dot, from the type and the pattern', () => {
    const result = fix(
      "export type Options = { retries?: number; 'a.b'?: string };\nexport const run = ({ retries, 'a.b': _ab }: Options) => retries;\n",
    );

    expect(result.tree['src/run.ts']).toBe(
      `${KEPT_TYPE}export const run = ({ retries }: Options) => retries;\n`,
    );
  });

  it('removes a member written on its own line', () => {
    const body = 'export function run({ retries }: Options) {\n  return retries;\n}\n';
    const result = fix(
      `export type Options = {\n  retries?: number;\n  verbose?: boolean;\n};\n${body}`,
    );

    expect(result.tree['src/run.ts']).toBe(
      `export type Options = {\n  retries?: number;\n};\n${body}`,
    );
  });

  it('declines when the unused option is the only one destructured', () => {
    const source =
      'export type Options = { retries?: number; verbose?: boolean };\nexport function run({ verbose }: Options) {\n  return 1;\n}\n';
    const result = fix(source);

    expect(result.tree['src/run.ts']).toBe(source);
    expect(result.notes).toMatchInlineSnapshot(`
      [
        "--fix left src/run.ts:1 unused-option: run.verbose it is the only property",
      ]
    `);
  });
});
