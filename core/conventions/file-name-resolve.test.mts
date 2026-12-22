import { describe, expect, it } from 'vitest';
import { conventionDefinitions } from './definitions.mts';
import { followedPolicy } from '../diff/git/test-support/followed-policy.mts';
import { fieldOf } from '../../shared/values/readers.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { loadLanguages, DEFAULT_PRESET } from '../languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET]);

const BIG_COMMENT = `// ${'x'.repeat(600 * 1024)}\n`;

function followed(files: Readonly<Record<string, string>>, config?: NitpickerConfig) {
  return followedPolicy(files, config).conventions;
}

const code = 'export const a = 1;\n';
const marked = `// @generated\n${code}`;

describe('file name casing in the head policy', () => {
  it('counts only source and test roots, not fixtures, generated code or other folders', () => {
    expect(
      followed({
        'src/kebab-one.ts': code,
        'src/kebab-two.ts': code,
        'src/__generated__/snake_one.ts': marked,
        'src/api/snake_pb.ts': marked,
        'scripts/snake_three.ts': code,
        'scripts/snake_four.ts': code,
        'e2e/snake_five.ts': code,
        'tests/fixtures/snake_six.ts': code,
        '.storybook/snake_seven.ts': code,
      }),
    ).toBeUndefined();
  });

  it('counts files with generated-looking names that carry no generator marker', () => {
    expect(
      followed({
        'src/kebab-one.ts': code,
        'src/__generated__/snake_one.ts': code,
        'src/api/snake_pb.ts': code,
      }),
    ).toEqual({ 'typescript.fileNames': 'snake_case' });
  });

  it('counts test roots and files too large to read', () => {
    expect(
      followed({
        'src/kebab-one.ts': code,
        'src/snake_big_one.ts': BIG_COMMENT,
        'src/snake_big_two.ts': BIG_COMMENT,
        'tests/snake_test_one.ts': code,
      }),
    ).toEqual({ 'typescript.fileNames': 'snake_case' });
  });

  it('follows the layout of the config', () => {
    expect(
      followed(
        {
          'lib/snake_one.ts': code,
          'lib/snake_two.ts': code,
          'src/kebab-one.ts': code,
        },
        { preset: DEFAULT_PRESET, layout: { sourceRoots: ['lib'] } },
      ),
    ).toEqual({ 'typescript.fileNames': 'snake_case' });
  });
});

describe('pinned conventions in the head policy', () => {
  const policyFor = (config: NitpickerConfig) =>
    followedPolicy({ 'src/kebab-one.ts': 'export const a = 1;\n' }, config);

  it('records a pin even when it equals the default, so the rule can skip the folder majority', () => {
    const policy = policyFor({
      preset: DEFAULT_PRESET,
      conventions: { 'typescript.fileNames': 'kebab-case' },
    });

    expect(fieldOf(policy, 'conventionPins')).toEqual({ 'typescript.fileNames': 'kebab-case' });
    expect(policy.conventions).toBeUndefined();
  });

  it('leaves the pins out of the policy when nothing is pinned', () => {
    expect(fieldOf(policyFor({ preset: DEFAULT_PRESET }), 'conventionPins')).toBeUndefined();
  });
});

describe('conventions per preset', () => {
  const nonPrettierIds = (preset: string) =>
    conventionDefinitions(preset)
      .map(({ id }) => id)
      .filter((id) => !id.startsWith('prettier.'));

  it('offers type import style to the typescript preset only', () => {
    expect(nonPrettierIds(DEFAULT_PRESET)).toEqual([
      'typescript.fileNames',
      'typescript.assertionHelpers',
      'typescript.detachedWorkRunners',
      'typescript.transactions',
      'typescript.softDeleteFilters',
      'typescript.routeAuth',
      'typescript.blankLines',
      'typescript.typeImports',
    ]);
    expect(nonPrettierIds('javascript')).toEqual([
      'typescript.fileNames',
      'typescript.assertionHelpers',
      'typescript.detachedWorkRunners',
      'typescript.transactions',
      'typescript.softDeleteFilters',
      'typescript.routeAuth',
      'typescript.blankLines',
    ]);
  });

  it('offers the JSX conventions to the typescript preset only', () => {
    const jsxIds = (preset: string) =>
      conventionDefinitions(preset)
        .map(({ id }) => id)
        .filter((id) => id.startsWith('prettier.jsx') || id === 'prettier.bracketSameLine');

    expect(jsxIds(DEFAULT_PRESET)).toEqual(['prettier.jsxQuotes', 'prettier.bracketSameLine']);
    expect(jsxIds('javascript')).toEqual([]);
  });
});
