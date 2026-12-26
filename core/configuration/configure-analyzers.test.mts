import { describe, expect, it } from 'vitest';
import { configuredAnalyzers } from '../../languages/typescript/preset/diff/configured-analyzers.mts';
import { resolveHeadPolicy } from '../../languages/typescript/preset/head-policy.mts';
import {
  MUTATION_ANALYZER_NAME,
  PYTHON_ANALYZER_NAME,
  createPythonAnalyzers,
} from '../../languages/python/adapters/python-analyzer.mts';
import { createJavaAnalyzer } from '../../languages/java/adapters/java-analyzer.mts';
import { createGoAnalyzers } from '../../languages/go/adapters/go-analyzer.mts';
import { configureAnalyzers } from './configure-analyzers.mts';
import { presetAnalyzers } from './preset-analyzers.mts';
import { analyzersOf, type Analyzer } from '../../shared/values/analyzers.mts';
import { fieldOf } from '../../shared/values/readers.mts';
import { analyzerNamed } from './test-support/analyzer-access.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import { describeConfigOverrides } from './config.mts';
import { validateConfig } from './validate.mts';
import { loadAllLanguages, DEFAULT_PRESET } from '../languages/language-table.mts';

await loadAllLanguages();

const packageAnalyzers = analyzersOf(configuredAnalyzers({}));

function pythonAnalyzers(): Analyzer[] {
  return analyzersOf(createPythonAnalyzers());
}

function javaAnalyzers(kotlin?: true): Analyzer[] {
  return analyzersOf([
    kotlin === undefined ? createJavaAnalyzer() : createJavaAnalyzer({ kotlin }),
  ]);
}

function goAnalyzers(): Analyzer[] {
  return analyzersOf(createGoAnalyzers());
}

describe('configureAnalyzers', () => {
  it('starts a custom analyzer with the environment of the run', () => {
    const config = { analyzers: [{ name: 'house-rules', command: './check.sh' }] };

    const configured = configureAnalyzers([], config, {
      headPolicy: undefined,
      environment: { HOUSE: 'rules' },
    });

    expect(
      fieldOf(
        analyzerNamed(configured, 'house-rules').createInvocation({ projectRoot: '/work' }),
        'env',
      ),
    ).toEqual({
      HOUSE: 'rules',
      NITPICKER_ANALYZER: 'house-rules',
      NITPICKER_PROJECT_ROOT: '/work',
    });
  });

  it('applies disable, custom analyzers and the legacy inventory in one place', () => {
    const config = {
      disable: ['duplicates'],
      analyzers: [{ name: 'house-rules', command: './check.sh' }],
      legacyInventory: 'config/legacy.json',
    };

    const configured = configureAnalyzers(packageAnalyzers, config, {
      headPolicy: resolveHeadPolicy(config),
      environment: {},
    });
    const names = configured.map(({ name }) => name);

    expect(names).not.toContain('duplicates');
    expect([...new Set(names)].sort()).toEqual([
      'coding-standards',
      'coupling',
      'coverage',
      'crap',
      'dead-code',
      'dependency-architecture',
      'entry-points',
      'eslint-errors',
      'eslint-lint',
      'eslint-logging',
      'eslint-module-effects',
      'house-rules',
      MUTATION_ANALYZER_NAME,
      'prettier-format',
      'structure',
      'test-console',
      'test-runtime',
      'typescript-typecheck',
    ]);
    expect(fieldOf(analyzerNamed(configured, 'coding-standards'), 'legacyInventory')).toBe(
      'config/legacy.json',
    );
  });

  it('hands the exclude globs and the snapshot to both Python analyzers', () => {
    const config = { preset: PYTHON_ANALYZER_NAME, exclude: ['gen/**'] };
    const context = { projectRoot: '/p', toolRoot: '/t', liveProjectRoot: '/p', snapshot: 'base' };

    const configured = configureAnalyzers(pythonAnalyzers(), config, {
      headPolicy: resolveHeadPolicy(config),
      environment: {},
    });

    expect(configured.map(({ name }) => name)).toEqual([
      PYTHON_ANALYZER_NAME,
      MUTATION_ANALYZER_NAME,
    ]);
    const parts = [PYTHON_ANALYZER_NAME, MUTATION_ANALYZER_NAME];
    expect(configured.map((analyzer) => analyzer.createInvocation(context).args)).toEqual(
      parts.map((part): unknown[] => [
        expect.stringMatching(/python-runner\.m[jt]s$/),
        '--part',
        part,
        '--project-root',
        '/p',
        '--live-root',
        '/p',
        '--exclude',
        'gen/**',
        '--snapshot',
        'base',
        '--legacy-inventory',
        'nitpicker.legacy.json',
      ]),
    );
  });

  it('leaves the mutation analyzer of another preset alone', () => {
    const config = { preset: DEFAULT_PRESET, exclude: ['gen/**'] };

    const configured = configureAnalyzers(packageAnalyzers, config, {
      headPolicy: resolveHeadPolicy(config),
      environment: {},
    });
    const mutation = analyzerNamed(configured, MUTATION_ANALYZER_NAME);
    const context = { projectRoot: '/p', policyRoot: '/p', toolRoot: '/t', snapshot: 'head' };

    expect(mutation.createInvocation(context).args).not.toContain('--exclude');
  });

  it('lets a Python project disable mutation testing alone, and python with it', () => {
    const configure = (disable: readonly string[]) => {
      const config = { preset: PYTHON_ANALYZER_NAME, disable };
      return configureAnalyzers(pythonAnalyzers(), config, {
        headPolicy: resolveHeadPolicy(config),
        environment: {},
      });
    };

    expect(configure([MUTATION_ANALYZER_NAME]).map(({ name }) => name)).toEqual([
      PYTHON_ANALYZER_NAME,
    ]);
    expect(configure([PYTHON_ANALYZER_NAME])).toEqual([]);
  });
});

describe('the baseline moves file', () => {
  const context = {
    projectRoot: '/p',
    policyRoot: '/p',
    toolRoot: '/t',
    liveProjectRoot: '/p',
    snapshot: 'head',
    baselineRoot: '/base',
    baselineMovesFile: '/tmp/moves.json',
  };

  function configuredArguments(
    preset: string,
    analyzers: readonly Analyzer[],
    name: string,
  ): readonly string[] {
    const config = { preset };
    const configured = configureAnalyzers(analyzers, config, {
      headPolicy: resolveHeadPolicy(config),
      environment: {},
    });
    return analyzerNamed(configured, name).createInvocation(context).args;
  }

  it('reaches the TypeScript structure analyzer, whose sibling-copy-edit reads the base', () => {
    const args = configuredArguments(DEFAULT_PRESET, packageAnalyzers, 'structure');

    expect(args.slice(-4)).toEqual([
      '--baseline-root',
      '/base',
      '--baseline-moves-file',
      '/tmp/moves.json',
    ]);
  });

  it('reaches the python runner, whose sibling-copy-edit reads the base facts', () => {
    const args = configuredArguments(PYTHON_ANALYZER_NAME, pythonAnalyzers(), PYTHON_ANALYZER_NAME);
    const at = args.indexOf('--baseline-moves-file');

    expect(args.slice(at, at + 2)).toEqual(['--baseline-moves-file', '/tmp/moves.json']);
    expect(
      configuredArguments(PYTHON_ANALYZER_NAME, pythonAnalyzers(), MUTATION_ANALYZER_NAME),
    ).not.toContain('--baseline-moves-file');
  });

  it.each<[string, () => Analyzer[], string]>([
    ['java', () => javaAnalyzers(), 'java'],
    ['kotlin', () => javaAnalyzers(true), 'kotlin'],
  ])('reaches the %s runner, whose sibling-copy-edit reads the base', (preset, analyzers, name) => {
    const args = configuredArguments(preset, analyzers(), name);
    const at = args.indexOf('--baseline-moves-file');

    expect(args.slice(at, at + 2)).toEqual(['--baseline-moves-file', '/tmp/moves.json']);
  });
});

describe('analyzer timeouts', () => {
  const MINUTE_MS = 60_000;

  function timeoutsOf(
    config: NitpickerConfig,
    analyzers: readonly Analyzer[] = packageAnalyzers,
  ): Record<string, unknown> {
    validateConfig(config);
    const configured = configureAnalyzers(analyzers, config, {
      headPolicy: resolveHeadPolicy(config),
      environment: {},
    });
    return Object.fromEntries(
      configured.map((analyzer) => [analyzer.name, fieldOf(analyzer, 'timeoutMs')]),
    );
  }

  it('sets the deadline of a built-in and a custom analyzer, in every preset', () => {
    const custom = [{ name: 'house-rules', command: './check.sh' }];
    const timeouts = timeoutsOf({
      analyzers: custom,
      analyzerTimeoutMinutes: { 'eslint-lint': 20, 'house-rules': 3 },
    });

    expect(timeouts['eslint-lint']).toBe(20 * MINUTE_MS);
    expect(timeouts['house-rules']).toBe(3 * MINUTE_MS);
    expect(timeouts['prettier-format']).toBe(timeoutsOf({})['prettier-format']);
    expect(
      timeoutsOf(
        { preset: 'python', analyzerTimeoutMinutes: { [PYTHON_ANALYZER_NAME]: 90 } },
        pythonAnalyzers(),
      )['python'],
    ).toBe(90 * MINUTE_MS);
    expect(
      (
        [
          ['java', javaAnalyzers()],
          ['kotlin', javaAnalyzers(true)],
          ['go', goAnalyzers().slice(0, 1)],
        ] as const
      ).map(
        ([preset, analyzers]) =>
          timeoutsOf({ preset, analyzerTimeoutMinutes: { [preset]: 120 } }, analyzers)[preset],
      ),
    ).toEqual([120 * MINUTE_MS, 120 * MINUTE_MS, 120 * MINUTE_MS]);
    expect(
      timeoutsOf(
        { preset: 'go', analyzerTimeoutMinutes: { [MUTATION_ANALYZER_NAME]: 90 } },
        goAnalyzers(),
      )[MUTATION_ANALYZER_NAME],
    ).toBe(90 * MINUTE_MS);
  });

  it('accepts a disabled analyzer and rejects an unknown one', () => {
    expect(
      timeoutsOf({
        disable: ['mutation'],
        analyzerTimeoutMinutes: { [MUTATION_ANALYZER_NAME]: 90 },
      })[MUTATION_ANALYZER_NAME],
    ).toBeUndefined();
    expect(() => timeoutsOf({ analyzerTimeoutMinutes: { eslnt: 5 } })).toThrow(
      /"analyzerTimeoutMinutes" names unknown analyzers: eslnt\. Known analyzers: .*eslint-lint/,
    );
  });

  it('knows custom-rules in TypeScript and JavaScript projects with no rule files', () => {
    const configured = configureAnalyzers(
      packageAnalyzers,
      { disable: ['custom-rules'], analyzerTimeoutMinutes: { 'custom-rules': 5 } },
      { headPolicy: resolveHeadPolicy({}), environment: {} },
    );

    expect(configured.map(({ name }) => name)).not.toContain('custom-rules');
    expect(() =>
      configureAnalyzers(
        goAnalyzers(),
        { preset: 'go', disable: ['custom-rules'] },
        {
          headPolicy: undefined,
          environment: {},
        },
      ),
    ).toThrow(/"disable" names unknown analyzers: custom-rules/);
  });

  it('is left out of the overrides that make up the policy hash', () => {
    expect(
      describeConfigOverrides({ analyzerTimeoutMinutes: { java: 60 }, disable: ['crap'] }),
    ).toEqual(['disable: ["crap"]']);
  });
});

describe('a config that names a preset no language serves', () => {
  it('adds only the repository checks and leaves the analyzers as they are', () => {
    const config = { preset: 'cobol' };
    const analyzers = presetAnalyzers(config, undefined, {});
    const configured = configureAnalyzers(analyzers, config, {
      headPolicy: undefined,
      environment: {},
    });

    expect(configured.map(({ name }) => name)).toEqual(
      analyzersOf(analyzers).map(({ name }) => name),
    );
  });
});
