import {
  chmodSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { ENGINE_FINDINGS_FILE } from '../../../../../shared/engine/engine-findings-file.mts';
import type { OxlintPlan, PlanGroup } from '../plan/oxlint-shapes.mts';
import { createProject } from '../test-support/oxlint-project.mts';
import { removedAfterAll, writeStubEngine } from '../test-support/engine-stub.mts';
import { SHARED_BUILD_DIRECTORY_ENVIRONMENT } from '../../../../../shared/processes/run-folder/run-folder.mts';
import { type EngineLint, withEngineLint } from './engine-pass.mts';
import { withEngineNotices } from '../../../../../shared/engine/notices/notice-scope.mts';
import { type TypedCoverage, withTypedCoverage } from '../plan/typed-groups.mts';
import { nativeCompilerPath } from '../../typed-engine/compiler-binary.mts';
import { residualResults } from './residual-run.mts';
import { isRunFile } from '../../../../../shared/project-files/folders/entry-digests.mts';

const TYPED_RULE = 'react-x/no-leaked-conditional-rendering';
const OWN_TYPED_RULE = 'nitpicker/no-mutating-method-in-domain';
const PLAIN_RULE = 'nitpicker/no-silent-catch';

const root = createProject('nitpicker-engine-lint-', {
  'tsconfig.json': JSON.stringify({
    compilerOptions: { strict: true, types: [], lib: ['ES2022'] },
  }),
  'src/a.ts': 'export const a = 1;\n',
  'src/b.ts': 'export const b = 1;\n',
});
removedAfterAll(root);

const argumentsFile = path.join(root, 'stub-arguments.txt');
const listFile = path.join(root, 'stub-files.tsv');
const stub = writeStubEngine(
  root,
  [
    ['src/a.ts', PLAIN_RULE, 1, 1, 'silent', 1, 9, [['kind', 'value']]],
    ['src/b.ts', TYPED_RULE, 2, 3, 'mutates'],
  ],
  { argumentsFile, listFile },
);

const typedPlan: OxlintPlan = {
  groups: [
    { files: ['src/a.ts', 'src/b.ts'], rules: { [TYPED_RULE]: 'error', [PLAIN_RULE]: 'error' } },
  ],
  noInlineConfig: [],
  typedPluginRules: [TYPED_RULE],
  ruleMessages: {},
  nativeRules: [],
};

function enginePass(projectConfigPath: string | undefined) {
  return {
    plan: typedPlan,
    projectRoot: root,
    projectConfigPath,
    environment: { ...process.env, NITPICKER_ENGINE: stub },
    timeoutMs: undefined,
  };
}

function answeredLint<Result>(
  pass: Parameters<typeof withEngineLint>[0],
  read: (engine: EngineLint) => Promise<Result>,
): Promise<Result> {
  return withEngineLint(pass, async ({ answer }) => read(await answer));
}

describe.skipIf(process.platform === 'win32')('the engine lint pass', () => {
  it('runs typed plugin rules on the engine with the project types and replays the findings', async () => {
    const { coverage, replay, replayFile } = await answeredLint(
      enginePass(path.join(root, 'tsconfig.json')),
      ({ environment, coverage }) => {
        const replayFile = String(environment[ENGINE_FINDINGS_FILE]);
        return Promise.resolve({ coverage, replay: readFileSync(replayFile, 'utf8'), replayFile });
      },
    );

    expect(readFileSync(argumentsFile, 'utf8').trim().split(' ')).toEqual([
      'typescript-lint',
      '--files',
      path.join(path.dirname(replayFile), 'files.tsv'),
      '--settings',
      path.join(path.dirname(replayFile), 'settings.txt'),
      '--rules',
      `no-silent-catch,${TYPED_RULE}`,
      '--out',
      path.join(path.dirname(replayFile), 'findings.json'),
      '--compiler',
      nativeCompilerPath({ compiler: 'tsrs' }),
      '--project',
      path.join(root, 'tsconfig.json'),
    ]);
    expect(coverage).toEqual({
      rules: new Set([TYPED_RULE]),
      files: new Set(['src/a.ts', 'src/b.ts']),
    });
    expect(replay).toBe(
      [
        JSON.stringify(['file', 'src/a.ts']),
        JSON.stringify(['file', 'src/b.ts']),
        JSON.stringify(['ownFile', 'src/a.ts']),
        JSON.stringify(['ownFile', 'src/b.ts']),
        JSON.stringify(['rule', PLAIN_RULE]),
        JSON.stringify(['rule', TYPED_RULE]),
        JSON.stringify(['typedFile', 'src/a.ts']),
        JSON.stringify(['typedFile', 'src/b.ts']),
        JSON.stringify(['typedRule', TYPED_RULE]),
        JSON.stringify([
          'finding',
          ['src/a.ts', PLAIN_RULE, 1, 1, 'silent', 1, 9, [['kind', 'value']]],
        ]),
        JSON.stringify(['finding', ['src/b.ts', TYPED_RULE, 2, 3, 'mutates']]),
        '',
      ].join('\n'),
    );
  });

  it.each([
    ['/tmp/nitpicker-typed.sock', ['--server', '/tmp/nitpicker-typed.sock']],
    ['off', []],
  ])('names the run shared typed server %s to the typed rules', async (address, expected) => {
    const pass = enginePass(path.join(root, 'tsconfig.json'));
    await answeredLint(
      { ...pass, environment: { ...pass.environment, NITPICKER_TYPED_SERVER: address } },
      () => Promise.resolve(undefined),
    );

    const engineArguments = readFileSync(argumentsFile, 'utf8').trim().split(' ');
    const project = engineArguments.indexOf('--project');
    expect(engineArguments.slice(project + 2)).toEqual(expected);
  });

  it('keeps its files in the folder the run removes', async () => {
    const run = mkdtempSync(path.join(root, 'run-'));
    vi.stubEnv(SHARED_BUILD_DIRECTORY_ENVIRONMENT, run);
    try {
      const pass = enginePass(path.join(root, 'tsconfig.json'));
      const replayFile = await answeredLint(pass, ({ environment }) =>
        Promise.resolve(String(environment[ENGINE_FINDINGS_FILE])),
      );
      expect(path.dirname(path.dirname(replayFile))).toBe(run);
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it('gives the typed rules queued behind the run shared typed server more time than the pass allows', async () => {
    const pass = enginePass(path.join(root, 'tsconfig.json'));
    const { coverage } = await answeredLint(
      {
        ...pass,
        timeoutMs: 1,
        environment: { ...pass.environment, NITPICKER_TYPED_SERVER: '/tmp/nitpicker-typed.sock' },
      },
      (engine) => Promise.resolve(engine),
    );

    expect(coverage.rules).toEqual(new Set([TYPED_RULE]));
  });

  it('hands the engine a TypeScript 7 copy of a config with removed options and removes it after', async () => {
    const legacy = createProject('nitpicker-engine-lint-legacy-', {
      'tsconfig.json': JSON.stringify({
        compilerOptions: { strict: true, baseUrl: '.', types: [], lib: ['ES2022'] },
      }),
      'src/a.ts': 'export const a = 1;\n',
      'src/b.ts': 'export const b = 1;\n',
    });
    removedAfterAll(legacy);
    const legacyArguments = path.join(legacy, 'stub-arguments.txt');
    const legacyStub = writeStubEngine(legacy, [['src/b.ts', TYPED_RULE, 2, 3, 'mutates']], {
      argumentsFile: legacyArguments,
      listFile: path.join(legacy, 'stub-files.tsv'),
    });
    const config = path.join(legacy, 'tsconfig.json');
    const { coverage } = await answeredLint(
      {
        ...enginePass(config),
        projectRoot: legacy,
        environment: { ...process.env, NITPICKER_ENGINE: legacyStub },
      },
      (engine) => Promise.resolve(engine),
    );
    const engineArguments = readFileSync(legacyArguments, 'utf8').trim().split(' ');
    const project = String(engineArguments[engineArguments.indexOf('--project') + 1]);

    expect(path.dirname(project)).toBe(legacy);
    expect(project).not.toBe(config);
    expect(isRunFile(path.basename(project))).toBe(true);
    expect(readdirSync(legacy).some((name) => isRunFile(name))).toBe(false);
    expect(coverage.rules.has(TYPED_RULE)).toBe(true);
  });

  it('notes a failure and leaves the engine rules unrun when the engine fails', async () => {
    const failing = path.join(root, 'failing-engine.sh');
    writeFileSync(failing, '#!/bin/sh\necho broken >&2\nexit 1\n');
    chmodSync(failing, 0o755);
    const environment = { ...process.env, NITPICKER_ENGINE: failing };
    const pass = { ...enginePass(path.join(root, 'tsconfig.json')), environment };

    const { value: replay, failures } = await withEngineNotices(() =>
      answeredLint(pass, ({ environment: replayed, coverage }) =>
        Promise.resolve({
          coverage,
          replay: readFileSync(String(replayed[ENGINE_FINDINGS_FILE]), 'utf8'),
        }),
      ),
    );

    expect(replay.coverage).toEqual({
      rules: new Set([TYPED_RULE]),
      files: new Set(['src/a.ts', 'src/b.ts']),
    });
    expect(replay.replay).not.toContain('finding');
    expect(failures.map(({ tool, rule, message }) => [tool, rule, message])).toEqual([
      [
        'eslint',
        'engine-unavailable',
        'The lint rules that run on the engine did not run: ' +
          'the engine failed: typescript-lint ended with status 1: broken. nitpicker does not start ESLint ' +
          'or the oxlint JavaScript plugin host in their place; install or fix the engine to check them.',
      ],
    ]);
  });

  it('notes the missing engine and leaves the engine rules unrun', async () => {
    const pass = enginePass(path.join(root, 'tsconfig.json'));
    const environment = { ...pass.environment, NITPICKER_ENGINE: 'off' };

    const {
      value: coverage,
      runNotes,
      failures,
    } = await withEngineNotices(() =>
      answeredLint({ ...pass, environment }, (engine) => Promise.resolve(engine.coverage)),
    );

    expect([coverage.rules, failures]).toEqual([new Set([TYPED_RULE]), []]);
    expect(runNotes.map(({ tool }) => tool)).toEqual(['eslint']);
  });

  it('asks the engine only for our own rules when the caller wants the original plugins', async () => {
    const pass = {
      ...enginePass(path.join(root, 'tsconfig.json')),
      parityOracle: 'original-plugins' as const,
    };

    const { value: coverage, runNotes } = await withEngineNotices(() =>
      answeredLint(pass, (engine) => Promise.resolve(engine.coverage)),
    );

    const engineArguments = readFileSync(argumentsFile, 'utf8').trim().split(' ');

    expect(engineArguments[engineArguments.indexOf('--rules') + 1]).toBe('no-silent-catch');
    expect([coverage.rules.size, runNotes]).toEqual([0, []]);
  });

  it('keeps typed plugin rules off the engine when the project has no types to give', async () => {
    const { coverage } = await answeredLint(enginePass(path.join(root, 'missing.json')), (engine) =>
      Promise.resolve(engine),
    );
    const engineArguments = readFileSync(argumentsFile, 'utf8').trim().split(' ');

    expect(engineArguments[engineArguments.indexOf('--rules') + 1]).toBe('no-silent-catch');
    expect(engineArguments).not.toContain('--compiler');
    expect(coverage.rules.size).toBe(0);
  });

  it('fails when our own typed rules have a project but no compiler', async () => {
    const pass = enginePass(path.join(root, 'tsconfig.json'));
    const groups = [{ files: ['src/a.ts'], rules: { [OWN_TYPED_RULE]: 'error' } }];
    const policy = path.join(root, 'compiler-policy.json');
    writeFileSync(policy, JSON.stringify({ tools: { typescript: { compiler: 'tsrs' } } }));
    const { failures } = await withEngineNotices(() =>
      answeredLint(
        {
          ...pass,
          plan: { ...typedPlan, groups, typedPluginRules: [OWN_TYPED_RULE] },
          environment: {
            ...pass.environment,
            NITPICKER_POLICY: policy,
            TSRS_BINARY: path.join(root, 'no-compiler'),
          },
        },
        (engine) => Promise.resolve(engine),
      ),
    );

    expect(failures.map(({ message }) => message)).toEqual([
      expect.stringMatching(
        /^Nitpicker's own lint rules that need types did not run: no TypeScript 7 compiler/u,
      ),
    ]);
  });

  it('asks the engine for our own typed rules also without types, and never hands them to ESLint', async () => {
    const groups = [{ files: ['src/a.ts'], rules: { [OWN_TYPED_RULE]: 'error' } }];
    const plan: OxlintPlan = { ...typedPlan, groups, typedPluginRules: [OWN_TYPED_RULE] };
    const { coverage } = await answeredLint(
      { ...enginePass(path.join(root, 'missing.json')), plan },
      (engine) => Promise.resolve(engine),
    );
    const engineArguments = readFileSync(argumentsFile, 'utf8').trim().split(' ');

    expect(engineArguments[engineArguments.indexOf('--rules') + 1]).toBe(
      'no-mutating-method-in-domain',
    );
    expect(coverage.rules.size).toBe(0);
    expect(withTypedCoverage(plan, coverage)).toEqual({ ...plan, typedPluginRules: [] });
  });
});

describe.skipIf(process.platform === 'win32')('testing-library rules on the engine', () => {
  const RULE = 'testing-library/no-debugging-utils';
  const ENGINE_ARGUMENTS = [
    'typescript-lint',
    '--files',
    'files.tsv',
    '--settings',
    'settings.txt',
    '--rules',
    RULE,
    '--testing-library-scope',
    '--out',
    'findings.json',
  ];
  const run = async (group: Partial<PlanGroup>) => {
    rmSync(argumentsFile, { force: true });
    rmSync(listFile, { force: true });
    await answeredLint(
      {
        ...enginePass(undefined),
        plan: {
          ...typedPlan,
          typedPluginRules: [],
          groups: [{ files: ['src/a.ts'], rules: { [RULE]: 'error' }, ...group }],
        },
      },
      (engine) => Promise.resolve(engine),
    );
    const read = (file: string) => (existsSync(file) ? readFileSync(file, 'utf8') : '');
    const engineArguments = read(argumentsFile).trim().split(' ').filter(Boolean);
    return {
      engineArguments: engineArguments.map((part) =>
        path.isAbsolute(part) ? path.basename(part) : part,
      ),
      listed: read(listFile).replaceAll(root, '<root>'),
    };
  };

  it('sends the project utils module as the fallback and keeps the import-following scope', async () => {
    const { engineArguments, listed } = await run({
      settings: { 'testing-library/utils-module': 'own-render' },
    });
    expect(engineArguments).toEqual(ENGINE_ARGUMENTS);
    expect(listed).toBe(
      '<root>/src/a.ts\tsrc/a.ts\ttesting-library/fallback-utils-module=own-render\n',
    );
  });

  it('sends an empty fallback for a group without settings', async () => {
    const { engineArguments, listed } = await run({});
    expect(engineArguments).toEqual(ENGINE_ARGUMENTS);
    expect(listed).toBe('<root>/src/a.ts\tsrc/a.ts\ttesting-library/fallback-utils-module=\n');
  });

  it('leaves the testing-library rules the engine lacks to the bridge', async () => {
    const { engineArguments, listed } = await run({
      rules: { [RULE]: 'error', 'testing-library/no-container': 'error' },
    });
    expect(engineArguments).toEqual(ENGINE_ARGUMENTS);
    expect(listed).toBe('<root>/src/a.ts\tsrc/a.ts\ttesting-library/fallback-utils-module=\n');
  });

  it('starts no engine run when the engine has none of the testing-library rules', async () => {
    const outcome = await run({ rules: { 'testing-library/no-container': 'error' } });
    expect(outcome).toEqual({ engineArguments: [], listed: '' });
  });

  it('keeps the rule on the bridge when the group sets another testing-library setting', async () => {
    const outcome = await run({
      settings: {
        'testing-library/utils-module': 'own-render',
        'testing-library/custom-renders': ['renderApp'],
      },
    });
    expect(outcome).toEqual({ engineArguments: [], listed: '' });
  });
});

describe('plans split by what the engine typed', () => {
  const group = (files: readonly string[], programRules?: readonly string[]): PlanGroup => ({
    files,
    rules: { [TYPED_RULE]: 'error', [PLAIN_RULE]: 'error' },
    ...(programRules === undefined ? {} : { programRules }),
  });
  const plan = (groups: readonly PlanGroup[]): OxlintPlan => ({ ...typedPlan, groups });
  const coverage: TypedCoverage = { rules: new Set([TYPED_RULE]), files: new Set(['a.ts']) };

  it('keeps the plan when the engine typed no rule', () => {
    const unchanged = plan([group(['a.ts'])]);
    expect(withTypedCoverage(unchanged, { rules: new Set(), files: new Set() })).toEqual(unchanged);
  });

  it('moves the typed rules onto the program for the files the engine did not type', () => {
    const split = withTypedCoverage(
      plan([group(['a.ts', 'b.ts'], ['other']), group(['c.ts']), group(['a.ts'])]),
      coverage,
    );

    expect(split.groups).toEqual([
      group(['a.ts'], ['other']),
      group(['b.ts'], ['other', TYPED_RULE]),
      group(['c.ts'], [TYPED_RULE]),
      group(['a.ts']),
    ]);
    expect(split.typedPluginRules).toEqual([]);
  });

  it('keeps a group with no typed rule as it is', () => {
    const plain: PlanGroup = { files: ['a.ts'], rules: { [PLAIN_RULE]: 'error' } };
    expect(withTypedCoverage(plan([plain]), coverage).groups).toEqual([plain]);
  });
});

describe('the residual ESLint pass beside the engine', () => {
  const residual = [{ files: ['src/a.ts'], rules: [PLAIN_RULE] }];
  const reported = [
    {
      filePath: path.join(root, 'src/a.ts'),
      messages: [
        { ruleId: PLAIN_RULE, message: 'kept', severity: 2, line: 1, column: 1 },
        { ruleId: TYPED_RULE, message: 'not asked for', severity: 2, line: 1, column: 1 },
        { message: 'no rule', severity: 2, line: 1, column: 1 },
      ],
    },
  ];

  async function environmentOf(replay: string | undefined) {
    const seen: Readonly<Record<string, string>>[] = [];
    const results = await residualResults(root, residual, {
      runEslintCli: (_files, environment = {}) => {
        seen.push(environment);
        return Promise.resolve(reported);
      },
      replay,
    });
    return { results, environment: seen[0] };
  }

  it('hands the engine replay to ESLint and keeps only the asked rules', async () => {
    const { results, environment } = await environmentOf('/tmp/replay.jsonl');

    expect(environment).toEqual({
      NITPICKER_DIFF_ESLINT_ONLY_RULES: JSON.stringify([PLAIN_RULE]),
      [ENGINE_FINDINGS_FILE]: '/tmp/replay.jsonl',
    });
    expect(results).toEqual([{ filePath: 'src/a.ts', messages: [reported[0]?.messages[0]] }]);
  });

  it('runs ESLint without a replay when the engine found nothing', async () => {
    const { environment } = await environmentOf(undefined);
    expect(environment).toEqual({ NITPICKER_DIFF_ESLINT_ONLY_RULES: JSON.stringify([PLAIN_RULE]) });
  });
});
