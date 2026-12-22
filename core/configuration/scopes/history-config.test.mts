import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { resolveHeadPolicy } from '../../../shared/head-policy.mts';
import { baseConfigCoveringHead } from '../../command/base-config/base-coverage.mts';
import { describeConfigOverrides } from '../config.mts';
import { configureAnalyzers } from '../configure-analyzers.mts';
import { presetAnalyzers } from '../preset-analyzers.mts';
import { validateConfig } from '../validate.mts';
import { invocationArgs } from '../test-support/analyzer-access.mts';
import { fieldOf } from '../../../shared/values/readers.mts';
import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import { checkoutModuleUrl } from '../../../shared/paths/checkout-module.mts';
import { loadLanguages, DEFAULT_PRESET } from '../../languages/language-table.mts';

await loadLanguages([DEFAULT_PRESET, 'java', 'python', 'go']);

const ENTRY = fileURLToPath(checkoutModuleUrl(new URL('../../bin.mjs', import.meta.url)));
const PRESETS = [DEFAULT_PRESET, 'javascript', 'java', 'kotlin', 'python'];

describe('history config', () => {
  it.each<[object]>([
    [{ history: {} }],
    [{ history: { coChange: false } }],
    [{ history: { coChange: true } }],
    [{ history: { coChange: true, commits: 2000, minSupport: 2, minConfidence: 1 } }],
    [{ history: { coChange: true, commits: 20, maxCommitFiles: 2, minConfidence: 0.01 } }],
    [{ history: { coChange: true, maxCommitFiles: 100 } }],
    [{ history: { coChange: false, commits: 500, minSupport: 3, minConfidence: 0.5 } }],
    ...PRESETS.map((preset): [object] => [{ preset, history: { coChange: true } }]),
  ])('accepts %j', (config) => {
    expect(validateConfig(config)).toEqual(config);
  });

  it.each([
    [{ history: [] }, /"history" must be an object/],
    [{ history: { coChange: 'yes' } }, /"history.coChange" must be true or false/],
    [{ history: { other: true } }, /unknown history key "other"/],
    [{ history: { commits: 100 } }, /"history.commits" has no effect until "history.coChange"/],
    [
      { history: { coChange: true, commits: 19 } },
      /"history.commits" must be a whole number from 20 to 2000/,
    ],
    [{ history: { coChange: true, commits: 2001 } }, /from 20 to 2000/],
    [{ history: { coChange: true, commits: 30.5 } }, /"history.commits" must be a whole number/],
    [
      { history: { coChange: true, minSupport: 1 } },
      /"history.minSupport" must be a whole number at least 2/,
    ],
    [
      { history: { coChange: true, maxCommitFiles: 1 } },
      /"history.maxCommitFiles" must be a whole number from 2 to 100/,
    ],
    [{ history: { coChange: true, maxCommitFiles: 101 } }, /from 2 to 100/],
    [{ history: { coChange: false, commits: 5 } }, /"history.commits" must be a whole number/],
    [
      { history: { coChange: true, minConfidence: 0 } },
      /"history.minConfidence" must be a number above 0/,
    ],
    [{ history: { coChange: true, minConfidence: 1.5 } }, /"history.minConfidence"/],
  ])('rejects %j', (config, message) => {
    expect(() => validateConfig(config)).toThrow(message);
  });

  it('takes layout.featureRoots with python, which runs the feature folder rules, without co-change', () => {
    const config = { preset: 'python', layout: { featureRoots: ['**/modules'] } };

    expect(validateConfig(config)).toEqual(config);
  });

  it.each(['java', 'kotlin'])(
    'takes layout.featureRoots and sharedRoots with %s, which runs the contract rule, with or without co-change',
    (preset) => {
      const layout = { featureRoots: ['**/modules'], sharedRoots: ['**/common'] };
      const configs = [
        { preset, layout },
        { preset, layout, history: { coChange: true } },
      ];

      expect(configs.map((config) => validateConfig(config))).toEqual(configs);
    },
  );

  it('keeps the source folder layout keys out of the other presets when co-change is on', () => {
    expect(() =>
      validateConfig({
        preset: 'java',
        layout: { sourceRoots: ['app'] },
        history: { coChange: true },
      }),
    ).toThrow(/sourceRoots/u);
  });

  it.each(PRESETS)('takes co-change exceptions with %s', (preset) => {
    const exceptions = [{ rule: 'co-change', paths: ['src/billing/**'], reason: 'one release' }];

    expect(validateConfig({ preset, exceptions })).toEqual({ preset, exceptions });
  });

  it('is listed as a config override and reaches the head policy', () => {
    const config = { history: { coChange: true, commits: 500 } };

    expect(describeConfigOverrides(config)).toEqual(['history: {"coChange":true,"commits":500}']);
    expect(resolveHeadPolicy(config).history).toEqual(config.history);
    expect(resolveHeadPolicy({})).toEqual({
      exclude: [],
      layout: {},
      exceptions: [],
      thresholds: {},
    });
  });
});

describe('the change-history analyzer', () => {
  const names = (config: NitpickerConfig) =>
    presetAnalyzers(config, undefined, {}).map(({ name }) => name);

  it.each(PRESETS)('is added to %s only when the project opts in', (preset) => {
    const without = names({ preset });

    expect({
      before: without.includes('change-history'),
      off: names({ preset, history: { coChange: false, commits: 500 } }),
      on: names({ preset, history: { coChange: true } }),
    }).toEqual({ before: false, off: without, on: [...without, 'change-history'] });
  });

  it.each([
    [DEFAULT_PRESET, ['coupling']],
    ['javascript', ['coupling']],
    ['java', ['java']],
    ['kotlin', ['kotlin']],
    ['python', ['python']],
    ['go', []],
  ])('shares a shard with the %s analyzers that publish imports', (preset, publishers) => {
    const analyzer = presetAnalyzers({ preset, history: { coChange: true } }, undefined, {}).find(
      ({ name }) => name === 'change-history',
    );

    expect(fieldOf(analyzer, 'colocatedWith')).toEqual(publishers);
  });

  it('can be disabled like any analyzer, and does not replace injected analyzers', () => {
    const config = { history: { coChange: true }, disable: ['change-history'] };

    expect(
      configureAnalyzers(presetAnalyzers(config, undefined, {}), config, {
        headPolicy: {},
        environment: {},
      }).map(({ name }) => name),
    ).toEqual(presetAnalyzers({}, undefined, {}).map(({ name }) => name));
    expect(presetAnalyzers(config, [{ name: 'fake' }], {})).toEqual([{ name: 'fake' }]);
  });

  it('runs the history runner on the snapshot it is given', () => {
    const analyzer = presetAnalyzers({ history: { coChange: true } }, undefined, {}).find(
      ({ name }) => name === 'change-history',
    );

    expect(invocationArgs(analyzer, { projectRoot: '/head', toolRoot: '/tool' })).toEqual([
      ENTRY,
      'history',
      '--check',
      'change-history',
      '--project-root',
      '/head',
    ]);
  });

  it('measures the base with the history settings of the head', () => {
    const history = { coChange: true, commits: 400 };

    expect(baseConfigCoveringHead({ preset: 'java' }, { history })).toEqual({
      preset: 'java',
      history,
    });
    expect(
      baseConfigCoveringHead({ history: { coChange: true, commits: 100 } }, { history }),
    ).toEqual({ history });
    expect(baseConfigCoveringHead({ history }, {})).toEqual({});
  });
});
