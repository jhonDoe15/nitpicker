import { afterAll, describe, expect, it } from 'vitest';
import { ownedPolicy, withProjectSettings } from './project-rules.mts';
import {
  layeredPolicy,
  PROJECT_LAYER_VARIABLE,
  projectLayerValue,
} from './test-support/engine-views.mts';
import type { FlatEntry } from './test-support/engine-views.mts';
import { temporaryProjects } from './test-support/layered-project.mts';

const projects = temporaryProjects();

afterAll(() => {
  projects.remove();
});

function merged(policyRules: Record<string, unknown>, projectRules: Record<string, unknown>) {
  const [, added] = withProjectSettings([{ rules: policyRules }], [{ rules: projectRules }]);
  return added?.['rules'];
}

describe('merging project settings into the policy', () => {
  it('combines scopes, names and ignores of both entries', () => {
    expect(
      withProjectSettings(
        [
          {
            files: [['x', 'y'], 'z'],
            ignores: ['i'],
            rules: { 'no-console': 'error' },
          },
        ],
        [{ name: 'house', files: ['p'], ignores: ['j'], rules: { 'no-console': 'warn' } }],
      ),
    ).toEqual([
      { files: [['x', 'y'], 'z'], ignores: ['i'], rules: { 'no-console': 'error' } },
      {
        name: 'house',
        files: [
          ['x', 'y', 'p'],
          ['z', 'p'],
        ],
        ignores: ['i', 'j'],
        rules: { 'no-console': ['warn'] },
      },
    ]);
  });

  it('takes the scope of the one entry that has files', () => {
    expect(
      withProjectSettings(
        [{ rules: { 'no-console': 'error' } }],
        [{ files: ['p'], rules: { 'no-console': 'warn' } }],
      ),
    ).toEqual([
      { rules: { 'no-console': 'error' } },
      { files: ['p'], rules: { 'no-console': ['warn'] } },
    ]);
    expect(
      withProjectSettings(
        [{ files: ['q'], rules: { 'no-console': 'error' } }],
        [{ rules: { 'no-console': 'warn' } }],
      ),
    ).toEqual([
      { files: ['q'], rules: { 'no-console': 'error' } },
      { files: ['q'], rules: { 'no-console': ['warn'] } },
    ]);
  });

  it('leaves entries without rules alone', () => {
    expect(withProjectSettings([{ files: ['q'] }], [{ rules: { 'no-console': 'warn' } }])).toEqual([
      { files: ['q'] },
    ]);
  });

  it('skips rules that either side turns off or the project leaves out', () => {
    expect(
      withProjectSettings(
        [{ rules: { a: 'off', b: ['error'], c: 'error', d: 'error', e: 0 } }],
        [{ rules: { a: 'warn', b: ['OFF'], d: 0, e: 'warn' } }],
      ),
    ).toEqual([{ rules: { a: 'off', b: ['error'], c: 'error', d: 'error', e: 0 } }]);
  });

  it('adds the project options of list rules that nitpicker lacks', () => {
    expect(
      merged(
        { 'no-restricted-syntax': ['error', 'A'] },
        { 'no-restricted-syntax': ['warn', 'A', 'B'] },
      ),
    ).toEqual({ 'no-restricted-syntax': ['warn', 'A', 'B'] });
  });

  it('keeps the policy options when the project gives none or the same', () => {
    expect(
      merged(
        { 'no-console': ['error', { allow: ['warn'] }], eqeqeq: ['error', 'always'] },
        {
          'no-console': 'warn',
          eqeqeq: ['warn', 'always'],
        },
      ),
    ).toEqual({
      'no-console': ['warn', { allow: ['warn'] }],
      eqeqeq: ['warn', 'always'],
    });
  });

  it('clamps thresholds to the stricter limit', () => {
    expect(
      merged(
        {
          'max-params': ['error', 3],
          complexity: ['error', { max: 5, variant: 'a' }],
          'max-depth': ['error', 4],
        },
        {
          'max-params': ['warn', { max: 2 }],
          complexity: ['warn', { max: 8, variant: 'a' }],
          'max-depth': ['warn', 9],
        },
      ),
    ).toEqual({
      'max-params': ['warn', 2],
      complexity: ['warn', { variant: 'a', max: 5 }],
      'max-depth': ['warn', 4],
    });
  });

  it('takes the project options when thresholds cannot be compared', () => {
    expect(
      merged(
        {
          'max-params': ['error', 3, 4],
          'max-lines': ['error', { max: 5, skip: true }],
          'max-depth': ['error', 4],
          'max-len': ['error', { max: 4 }],
          'max-nested-callbacks': ['error', 'x'],
        },
        {
          'max-params': ['warn', 2],
          'max-lines': ['warn', { max: 8, skip: false }],
          'max-depth': ['warn', 'deep'],
          'max-len': ['warn', { max: 'wide' }],
          'max-nested-callbacks': ['warn', 3],
        },
      ),
    ).toEqual({
      'max-params': ['warn', 2],
      'max-lines': ['warn', { max: 8, skip: false }],
      'max-depth': ['warn', 'deep'],
      'max-len': ['warn', { max: 'wide' }],
      'max-nested-callbacks': ['warn', 3],
    });
  });

  it('collects the rules, plugins and settings the policy owns', () => {
    expect(
      ownedPolicy([
        { rules: { a: 'error', b: 'off' }, plugins: { p: {} }, settings: { s: 1 } },
        { files: ['x'] },
      ]),
    ).toEqual({ enabled: new Set(['a']), plugins: new Set(['p']), settings: new Set(['s']) });
  });
});

async function layered(
  policy: readonly FlatEntry[],
  config: string,
  addsRules = true,
): Promise<FlatEntry[]> {
  const root = projects.create({ 'eslint.config.mjs': config });
  const value = projectLayerValue(
    { precedence: ['nitpicker', 'project'], projectConfigFile: 'eslint.config.mjs' },
    { liveProjectRoot: root, addsRules },
  );
  return layeredPolicy(policy, { [PROJECT_LAYER_VARIABLE]: value });
}

const OWNED = [
  {
    plugins: { nitpicker: {}, owned: {} },
    settings: { 'owned-setting': 1 },
    rules: { 'no-console': 'error' },
  },
];

describe('layering the project config over the policy', () => {
  it('ignores an empty layer value', async () => {
    expect(await layeredPolicy(OWNED, { [PROJECT_LAYER_VARIABLE]: '' })).toEqual(OWNED);
  });

  it('adds global ignores without negations', async () => {
    expect(
      await layered(
        [],
        "export default [{ ignores: ['dist/**', '!keep'] }, { ignores: ['!only'] }];\n",
      ),
    ).toEqual([{ ignores: ['dist/**'] }]);
  });

  it('adds globals, settings, plugins and rules the policy does not own', async () => {
    const entries = await layered(
      OWNED,
      `const house = { rules: {} };
export default [
  {
    name: 'house',
    files: ['src/**'],
    plugins: { house, owned: house, nitpicker: house },
    languageOptions: { globals: { window: 'readonly' } },
    settings: { shared: 1, 'owned-setting': 2, 'nitpicker-x': 3, owned: 4, 'owned/sub': 5 },
    rules: { eqeqeq: 'error', 'no-console': 'warn', 'nitpicker/own': 'error', 'house/r': 'error' },
  },
  { rules: { 'no-console': 'warn' } },
  { languageOptions: { globals: { other: 'readonly' } } },
];
`,
    );
    expect(entries).toEqual([
      {
        name: 'house',
        files: ['src/**'],
        plugins: { house: { rules: {} } },
        languageOptions: { globals: { window: 'readonly' } },
        settings: { shared: 1 },
        rules: { eqeqeq: 'error', 'house/r': 'error' },
      },
      { languageOptions: { globals: { other: 'readonly' } } },
      ...OWNED,
    ]);
  });
});

describe('project config entries with a base path', () => {
  it('moves patterns under the base path and keeps the project first when asked', async () => {
    const entries = await layered(
      [],
      `export default [
  { basePath: 'pkg', files: ['*.ts', ['a/*.ts', 'b/*.ts']], ignores: ['x/**', '!y'], languageOptions: { globals: { g: 'readonly' } } },
  { basePath: 'pkg', languageOptions: { globals: { h: 'readonly' } } },
  { basePath: 'pkg', ignores: ['dist'] },
  { basePath: '.', languageOptions: { globals: { i: 'readonly' } } },
  { basePath: 'pkg', files: [42], languageOptions: { globals: { j: 'readonly' } } },
];
`,
    );
    expect(entries).toEqual([
      {
        files: ['pkg/*.ts', ['pkg/a/*.ts', 'pkg/b/*.ts']],
        ignores: ['pkg/x/**', '!pkg/y'],
        languageOptions: { globals: { g: 'readonly' } },
      },
      { files: ['pkg/**'], languageOptions: { globals: { h: 'readonly' } } },
      { ignores: ['pkg/dist'] },
      { languageOptions: { globals: { i: 'readonly' } } },
      { files: [42], languageOptions: { globals: { j: 'readonly' } } },
    ]);
  });
});
