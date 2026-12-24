import { fieldOf, textsOf } from '../../../../shared/values/readers.mts';
import { symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { normalizeMutation } from '../../adapters/quality-areas/reporting/tests.mts';
import { withoutProjectIgnoredMutants } from '../../adapters/quality-areas/typed/mutation.mts';
import { strykerIgnoredNotices as untypedStrykerIgnoredNotices } from './ignored-notices.mts';
import { readStrykerProjectConfig as untypedReadStrykerProjectConfig } from './stryker-project-config.mts';
import {
  layeredStrykerConfig,
  type Policy,
  resolveHeadPolicy,
  type ToolSettings,
  validateConfig,
  withHeadCheckoutFacts,
} from './test-support/policy-views.mts';
import { useTemporaryProjects } from '../test-support/temporary-projects.mts';

const readStrykerProjectConfig: (projectRoot: string) => unknown = untypedReadStrykerProjectConfig;
const strykerIgnoredNotices: (options: {
  config: Record<string, unknown>;
  projectRoot: string;
}) => unknown = untypedStrykerIgnoredNotices;

const { projectWith } = useTemporaryProjects('nitpicker-stryker-config-');

const ORDERINGS = [['nitpicker'], ['project'], ['project', 'nitpicker'], ['nitpicker', 'project']];
const EACH_ORDERING = ORDERINGS.map((precedence) => [precedence]);

const NITPICKER = {
  mutate: ['src/**/*.ts'],
  testRunner: 'jest',
  checkers: ['typescript'],
  plugins: ['/pinned/jest-runner.js'],
  reporters: ['json'],
  thresholds: { break: 0 },
  timeoutMS: 10_000,
  testRunnerNodeArgs: ['--experimental-vm-modules'],
  ignorePatterns: ['reports', '!.nitpicker-diff-stryker.*'],
};

const PROJECT = {
  mutate: ['lib/**'],
  testRunner: 'command',
  checkers: [],
  plugins: ['./my-reporter.js'],
  reporters: ['html'],
  thresholds: { break: 90 },
  tempDirName: 'elsewhere',
  timeoutMS: 60_000,
  concurrency: 2,
  mutator: { excludedMutations: ['StringLiteral'] },
  testRunnerNodeArgs: ['--max-old-space-size=4096'],
  ignorePatterns: ['fixtures'],
};

function strykerSettings(policy: Policy): ToolSettings | undefined {
  const { stryker } = policy.tools ?? {};
  return stryker;
}

function settingsFor(precedence: string[], project: Record<string, unknown> = PROJECT) {
  const root = projectWith({ 'stryker.config.json': JSON.stringify(project) });
  return strykerSettings(resolveHeadPolicy({ tools: { stryker: { precedence } } }, root));
}

const MALFORMED_CONFIGS: [Record<string, string>, string][] = [
  [{}, '"tools.stryker.precedence" lists "project" but a Stryker config (stryker.conf.json'],
  [{ 'stryker.config.json': '{broken' }, 'stryker.config.json is not valid JSON'],
  [{ 'stryker.config.json': '[]' }, 'stryker.config.json must contain a JSON object'],
  [{ 'stryker.config.mjs': 'export default 3;' }, 'must export an object as its default'],
  [
    { 'stryker.config.mjs': "throw new Error('boom');" },
    'stryker.config.mjs could not be loaded: boom',
  ],
  [{ 'stryker.config.json': '{"ignorePatterns":"x"}' }, '"ignorePatterns" must be an array'],
  [
    { 'stryker.config.json': '{"mutator":{"excludedMutations":[1]}}' },
    '"mutator.excludedMutations" must be an array of strings',
  ],
  [{ 'stryker.config.json': '{"mutator":"all"}' }, '"mutator" must be an object'],
  [{ 'stryker.config.json': '{"mutator":[]}' }, '"mutator" must be an object'],
  [{ 'stryker.config.json': '{"timeoutMS":"fast"}' }, '"timeoutMS" must be a number'],
];

describe('the project Stryker config', () => {
  it.each(EACH_ORDERING)('layers %j over the config nitpicker needs', (precedence) => {
    const layered = layeredStrykerConfig(NITPICKER, settingsFor(precedence));
    const usesProject = precedence.includes('project');

    expect(layered).toEqual({
      ...NITPICKER,
      ...(usesProject
        ? {
            timeoutMS: precedence[0] === 'project' ? 60_000 : 10_000,
            concurrency: 2,
            mutator: { excludedMutations: ['StringLiteral'] },
            testRunnerNodeArgs: ['--experimental-vm-modules', '--max-old-space-size=4096'],
            ignorePatterns: ['fixtures', 'reports', '!.nitpicker-diff-stryker.*'],
          }
        : {}),
    });
  });

  it.each(EACH_ORDERING)('keeps one mutator block whole with %j', (precedence) => {
    const own = { mutator: { excludedMutations: ['ArrowFunction'], plugins: [] } };
    const layered = layeredStrykerConfig(own, settingsFor(precedence));

    expect(fieldOf(layered, 'mutator')).toEqual(
      precedence[0] === 'project' ? PROJECT.mutator : own.mutator,
    );
  });

  it('lets the project run only the tests related to the mutated files with Vitest', () => {
    const own = {
      ...NITPICKER,
      vitest: { configFile: 'vitest.quality.config.ts', related: false },
    };
    const project = { vitest: { configFile: 'elsewhere.ts', related: true } };
    const layered = (precedence: string[], base: Record<string, unknown>) =>
      layeredStrykerConfig(base, settingsFor(precedence, project));

    expect(layered(['project', 'nitpicker'], own)).toEqual({
      ...NITPICKER,
      vitest: { configFile: 'vitest.quality.config.ts', related: true },
    });
    expect(layered(['nitpicker', 'project'], own)).toEqual({ ...NITPICKER, vitest: own.vitest });
    expect(layered(['project', 'nitpicker'], NITPICKER)).toEqual(NITPICKER);
    expect(layeredStrykerConfig(own, settingsFor(['project'], PROJECT))).toEqual({
      ...NITPICKER,
      timeoutMS: 60_000,
      concurrency: 2,
      mutator: { excludedMutations: ['StringLiteral'] },
      testRunnerNodeArgs: ['--experimental-vm-modules', '--max-old-space-size=4096'],
      ignorePatterns: ['fixtures', 'reports', '!.nitpicker-diff-stryker.*'],
      vitest: own.vitest,
    });
  });

  it('rejects a vitest.related that is not true or false', () => {
    expect(() =>
      layeredStrykerConfig(NITPICKER, settingsFor(['project'], { vitest: { related: 'yes' } })),
    ).toThrow('"vitest.related" must be true or false');
  });

  it('never lets the project lower a timeout below what nitpicker or Stryker uses', () => {
    const lowered = { timeoutMS: 1, timeoutFactor: 0.1, dryRunTimeoutMinutes: 0 };
    const raised = { timeoutMS: 20_000, timeoutFactor: 3, dryRunTimeoutMinutes: 30 };
    const layered = (own: Record<string, unknown>, project: Record<string, unknown>) =>
      layeredStrykerConfig(own, settingsFor(['project', 'nitpicker'], project));

    expect(layered({ timeoutMS: 10_000, timeoutFactor: 2 }, lowered)).toEqual({
      timeoutMS: 10_000,
      timeoutFactor: 2,
      dryRunTimeoutMinutes: 5,
      ignorePatterns: [],
    });
    const { timeoutFactor, ...defaulted } = layered({}, lowered);
    expect(timeoutFactor).toBeCloseTo(1.5);
    expect(defaulted).toEqual({ timeoutMS: 5000, dryRunTimeoutMinutes: 5, ignorePatterns: [] });
    expect(layered({ timeoutMS: 10_000 }, raised)).toEqual({ ...raised, ignorePatterns: [] });
    expect(layered({ timeoutMS: 10_000 }, {})).toEqual({ timeoutMS: 10_000, ignorePatterns: [] });
  });

  it('reads the first config in Stryker order, from JSON, ES module and CommonJS files', () => {
    const json = projectWith({
      'stryker.conf.json': '{"concurrency": 1}',
      'stryker.config.mjs': 'export default { concurrency: 2 };',
    });
    const esm = projectWith({
      'stryker.config.mjs': "export default { concurrency: 2, reporters: ['html'] };",
    });
    const cjs = projectWith({
      'package.json': '{"type":"module"}',
      '.stryker.conf.cjs': 'module.exports = { ignoreStatic: true, warnings: false };',
    });

    expect(readStrykerProjectConfig(json)).toEqual({ concurrency: 1 });
    expect(readStrykerProjectConfig(esm)).toEqual({ concurrency: 2 });
    expect(readStrykerProjectConfig(cjs)).toEqual({ ignoreStatic: true, warnings: false });
  });

  it.each(MALFORMED_CONFIGS)('is a tool error for %j', (files, message) => {
    const root = projectWith(files);
    const settings = strykerSettings(
      resolveHeadPolicy({ tools: { stryker: { precedence: ['project'] } } }, root),
    );

    expect(fieldOf(settings, 'projectConfigError')).toContain(message);
    expect(() => layeredStrykerConfig(NITPICKER, settings)).toThrow(message);
  });

  it('is a tool error when a symlink moves the config out of the project', () => {
    const outside = projectWith({ 'stryker.config.json': '{}' });
    const linked = projectWith({});
    symlinkSync(
      path.join(outside, 'stryker.config.json'),
      path.join(linked, 'stryker.config.json'),
    );

    expect(() => readStrykerProjectConfig(linked)).toThrow('must stay inside the project');
  });

  it('is a tool error when the head policy carries no project config', () => {
    expect(() => layeredStrykerConfig(NITPICKER, { precedence: ['project'] })).toThrow(
      'The head policy is missing the Stryker project config',
    );
  });

  it('is not read without the opt-in, even when it cannot be parsed', () => {
    const root = projectWith({ 'stryker.config.json': '{broken' });
    const policy = resolveHeadPolicy({ tools: { stryker: { precedence: ['nitpicker'] } } }, root);

    expect(strykerSettings(policy)).toEqual({ precedence: ['nitpicker'] });
    expect(layeredStrykerConfig(NITPICKER, strykerSettings(policy))).toBe(NITPICKER);
  });

  it('applies the head checkout config to the base snapshot', () => {
    const head = resolveHeadPolicy(
      { tools: { stryker: { precedence: ['project'] } } },
      projectWith({ 'stryker.config.json': '{"concurrency": 3}' }),
    );
    const base = withHeadCheckoutFacts(
      { exclude: ['old/**'], tools: { stryker: { precedence: ['project'] } } },
      head,
    );

    expect(strykerSettings(base)).toEqual(strykerSettings(head));
    expect(fieldOf(layeredStrykerConfig(NITPICKER, strykerSettings(base)), 'concurrency')).toBe(3);
    expect(
      withHeadCheckoutFacts({ tools: { stryker: { precedence: ['nitpicker'] } } }, head).tools,
    ).toEqual({ stryker: { precedence: ['nitpicker'] } });
  });

  it('follows a head that removed the opt-in, with or without a stryker setting', () => {
    const root = projectWith({ 'stryker.config.json': '{"concurrency": 3}' });
    const base = { tools: { stryker: { precedence: ['project'] } } };

    expect(strykerSettings(withHeadCheckoutFacts(base, resolveHeadPolicy({}, root)))).toEqual({
      precedence: ['nitpicker'],
    });
    expect(
      strykerSettings(
        withHeadCheckoutFacts(base, resolveHeadPolicy({ tools: { stryker: {} } }, root)),
      ),
    ).toEqual({ precedence: ['nitpicker'] });
    expect(
      strykerSettings(
        withHeadCheckoutFacts(
          base,
          resolveHeadPolicy({ tools: { stryker: { precedence: ['nitpicker'] } } }, root),
        ),
      ),
    ).toEqual({ precedence: ['nitpicker'] });
  });

  it('does not run the project config when mutation is disabled', () => {
    const root = projectWith({ 'stryker.config.mjs': "throw new Error('ran');" });
    const config = { tools: { stryker: { precedence: ['project'] } } };

    expect(strykerSettings(resolveHeadPolicy({ ...config, disable: ['mutation'] }, root))).toEqual({
      precedence: ['project'],
    });
    expect(strykerSettings(resolveHeadPolicy(config, root))?.['projectConfigError']).toBe(
      'stryker.config.mjs could not be loaded: ran',
    );
  });
});

function strykerMutant(line: number, mutatorName: string, excluded: string[], comment?: string) {
  const reason =
    comment ??
    (excluded.includes(mutatorName)
      ? `Ignored because of excluded mutation "${mutatorName}"`
      : undefined);
  return {
    mutatorName,
    replacement: `${mutatorName} replacement`,
    location: { start: { line, column: 1 }, end: { line, column: 9 } },
    ...(reason === undefined
      ? { status: 'Survived' }
      : { status: 'Ignored', statusReason: reason }),
  };
}

function mutationFindings(precedence: string[]) {
  const settings = settingsFor(precedence, { mutator: { excludedMutations: ['StringLiteral'] } });
  const applied = layeredStrykerConfig({ plugins: [] }, settings);
  const excluded = textsOf(fieldOf(fieldOf(applied, 'mutator'), 'excludedMutations'));
  const mutants = [
    strykerMutant(1, 'ConditionalExpression', excluded),
    strykerMutant(1, 'StringLiteral', excluded),
    strykerMutant(3, 'ArrowFunction', excluded, 'legacy'),
    strykerMutant(4, 'StringLiteral', excluded, 'hand-checked'),
  ];
  const report = { files: { 'src/grade.ts': { mutants } } };
  return normalizeMutation(withoutProjectIgnoredMutants(report, applied), 'm')
    .filter(({ classification }) => classification === 'enforceable')
    .map(
      ({ rule, identity, location }) =>
        `${String(location?.line)} ${rule} ${String(identity.split('|')[0])}`,
    )
    .toSorted();
}

describe('mutants the project config excludes', () => {
  it.each(EACH_ORDERING)('with %j, are reported only without the opt-in', (precedence) => {
    expect(mutationFindings(precedence)).toEqual([
      '1 mutant-survived ConditionalExpression',
      ...(precedence.includes('project') ? [] : ['1 mutant-survived StringLiteral']),
      '3 mutant-ignored ArrowFunction',
      '4 mutant-ignored StringLiteral',
    ]);
  });

  it('drops a static mutant only when the project ignores static mutants', () => {
    const staticMutant = {
      mutatorName: 'StringLiteral',
      status: 'Ignored',
      static: true,
      statusReason: 'Static mutant (and "ignoreStatic" was enabled)',
    };
    const report = { files: { 'src/a.ts': { mutants: [staticMutant] } } };
    const kept = (project: Record<string, unknown>) =>
      withoutProjectIgnoredMutants(
        report,
        layeredStrykerConfig({}, settingsFor(['project'], project)),
      ).files?.['src/a.ts']?.mutants?.length;

    const config = layeredStrykerConfig({}, settingsFor(['project'], {}));

    expect(withoutProjectIgnoredMutants({}, config)).toEqual({ files: {} });
    expect(withoutProjectIgnoredMutants({ files: { 'src/b.ts': {} } }, config)).toEqual({
      files: { 'src/b.ts': { mutants: [] } },
    });
    expect(kept({ ignoreStatic: true })).toBe(0);
    expect(kept({})).toBe(1);
    expect(kept({ mutator: { excludedMutations: ['StringLiteral'] } })).toBe(1);
  });
});

describe('the Stryker precedence setting', () => {
  it.each([[undefined], ['typescript'], ['javascript']])(
    'accepts every ordering with the %s preset',
    (preset) => {
      const configs = ORDERINGS.map((precedence) => ({
        preset,
        tools: { stryker: { precedence } },
      }));

      expect(configs.map((config) => validateConfig(config))).toEqual(configs);
      expect(() => validateConfig({ preset, tools: { stryker: { precedence: [] } } })).toThrow(
        '"tools.stryker.precedence" must list "project", "nitpicker" or both, each once, highest first',
      );
    },
  );

  it('is an unknown tool outside the TypeScript and JavaScript presets', () => {
    expect(() =>
      validateConfig({ preset: 'python', tools: { stryker: { precedence: ['project'] } } }),
    ).toThrow('"tools" names unknown tool "stryker"');
  });

  it('prints a notice for an ignored Stryker config while mutation testing runs', () => {
    const root = projectWith({ '.stryker.config.mjs': 'export default {};' });
    const notices = (config: Record<string, unknown>) =>
      strykerIgnoredNotices({ config, projectRoot: root });

    expect(notices({})).toEqual([
      'Ignoring .stryker.config.mjs; opt in with "tools": { "stryker": { "precedence": ["project", "nitpicker"] } }',
    ]);
    expect(notices({ tools: { stryker: { precedence: ['nitpicker', 'project'] } } })).toEqual([]);
    expect(notices({ disable: ['mutation'] })).toEqual([]);
    expect(strykerIgnoredNotices({ config: {}, projectRoot: projectWith({}) })).toEqual([]);
  });
});
