import { execFileSync } from 'node:child_process';
import { existsSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { beforeAll, describe, expect, it, vi } from 'vitest';
import { temporaryProjectMaker } from '../../core/test-support/temporary-roots.mts';
import { checkoutEffects, coverageCheckExitCode } from './coverage-check.mts';

const project = temporaryProjectMaker('coverage-check-');
const GIT_TIMEOUT_MS = 10_000;

function recorded(
  changed: readonly string[],
  outcomes: readonly boolean[] = [true, true],
  stale: readonly string[] = [],
  packs = true,
) {
  const write = vi.fn<(text: string) => void>();
  const runs: { args: readonly string[]; results: string | undefined }[] = [];
  const clear = vi.fn<(folder: string) => void>();
  const generated: string[] = [];
  const packChecks: string[] = [];
  return {
    packChecks,
    generated,
    clear,
    runs,
    write,
    effects: {
      changed: () => changed,
      filesIn: () => ['one.mts', 'one.test.mts'],
      clear,
      passes: (args: readonly string[], environment: NodeJS.ProcessEnv) => {
        if (String(args[0]).startsWith('scripts/')) {
          generated.push(args.join(' '));
          return !stale.includes(String(args[0]));
        }
        if (args.includes('core/pack-contents.test.mts') && !args.includes('--coverage')) {
          packChecks.push(args.join(' '));
          return packs;
        }
        runs.push({ args, results: environment['NITPICKER_TEST_RESULTS'] });
        return outcomes[runs.length - 1] ?? false;
      },
      stderr: { write },
    },
  };
}

function filters(args: readonly string[] | undefined): readonly string[] {
  return (args ?? []).slice(4, args?.indexOf('--passWithNoTests'));
}

describe('the coverage check', () => {
  it('runs the tests beside each changed source, then judges their coverage', () => {
    const { effects, runs, clear } = recorded([
      'core/a/one.mts',
      'shared/b/two.test.mts',
      'README.md',
    ]);

    expect(coverageCheckExitCode([], {}, effects)).toBe(0);
    expect(filters(runs[0]?.args)).toEqual(['core/a/one.test.mts', 'shared/b/two.test.mts']);
    expect(runs[0]?.args.filter((arg) => arg.startsWith('--coverage.include='))).toEqual([
      '--coverage.include=core/a/one.mts',
    ]);
    expect(clear).toHaveBeenCalledExactlyOnceWith('reports/coverage-check');
    expect(runs[0]?.args.slice(-5)).toEqual([
      '--coverage.reporter=json',
      '--coverage.reportsDirectory=reports/coverage-check/results',
      '--reporter=default',
      '--reporter=json',
      '--outputFile.json=reports/coverage-check/results/test-report.json',
    ]);
    expect(runs[1]).toEqual({
      args: [
        'core/cli.mts',
        '--base',
        'origin/integration',
        '--analyzer',
        'coverage',
        '--analyzer',
        'crap',
        '--output',
        'reports/coverage-check/report',
      ],
      results: 'reports/coverage-check/results',
    });
  });

  it('runs no test file outside the change when nothing is beside a source', () => {
    const { effects, runs } = recorded(['core/a/one.mts']);

    coverageCheckExitCode([], {}, { ...effects, filesIn: () => ['one.mts'] });

    expect(filters(runs[0]?.args)).toEqual(['core/a/one.mts']);
  });

  it.each([
    [['docs/a.md']],
    [['core/a/fixtures/x.mts']],
    [['core/a/types.d.mts']],
    [['engine/src/lib.rs']],
  ])('checks only the generated files for %o', (changed) => {
    const { effects, runs, write } = recorded(changed);

    expect(coverageCheckExitCode([], {}, effects)).toBe(0);
    expect(runs).toEqual([]);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      'coverage check: no TypeScript or JavaScript code changed, no coverage was judged\n',
    );
  });

  it.each([
    [true, 0, 'coverage check: only tests changed, they passed and no coverage was judged\n'],
    [false, 1, 'coverage check failed: the tests did not pass\n'],
  ])('runs changed tests when no source changed, passing: %o', (passed, exitCode, message) => {
    const { effects, runs, write } = recorded(['core/a/one.test.mts'], [passed]);

    expect(coverageCheckExitCode([], {}, effects)).toBe(exitCode);
    expect(runs.map(({ args }) => args.slice(4))).toEqual([
      ['core/a/one.test.mts', '--passWithNoTests'],
    ]);
    expect(write).toHaveBeenCalledExactlyOnceWith(message);
  });

  it('writes the uncommitted rule data before it looks for outdated files', () => {
    const { effects, generated } = recorded([]);

    coverageCheckExitCode([], {}, effects);

    expect(generated).toEqual([
      'scripts/reference/gen-rules.mjs --data',
      'scripts/reference/gen-rules.mjs --check',
      'scripts/gen-checks.mts --check',
    ]);
  });

  it.each(['scripts/reference/gen-rules.mjs', 'scripts/gen-checks.mts'])(
    'fails before any test when %s finds an outdated file, also without a code change',
    (script) => {
      const { effects, runs, write } = recorded(['languages/java/rule.xml'], [], [script]);

      expect(coverageCheckExitCode([], {}, effects)).toBe(1);
      expect(runs).toEqual([]);
      expect(write).toHaveBeenCalledExactlyOnceWith(
        'coverage check failed: generated files are out of date\n',
      );
    },
  );

  it('checks the engine for warnings only when its code changed', () => {
    const { effects, generated } = recorded(['engine/src/lib.rs']);
    const { effects: untouched, generated: others } = recorded(['engine/README.md']);

    expect(coverageCheckExitCode([], {}, effects)).toBe(0);
    expect(coverageCheckExitCode([], {}, untouched)).toBe(0);
    expect(generated).toEqual([...others, 'scripts/check/engine-warnings.mts']);
    expect(others).toEqual([
      'scripts/reference/gen-rules.mjs --data',
      'scripts/reference/gen-rules.mjs --check',
      'scripts/gen-checks.mts --check',
    ]);
  });

  it('fails before any test when the engine has a warning', () => {
    const { effects, runs, write } = recorded(
      ['engine/src/lib.rs', 'core/a/one.mts'],
      [],
      ['scripts/check/engine-warnings.mts'],
    );

    expect(coverageCheckExitCode([], {}, effects)).toBe(1);
    expect(runs).toEqual([]);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      'coverage check failed: the engine does not build without warnings\n',
    );
  });

  it.each([
    [['package.json'], 1],
    [['shared/a/texts.json'], 1],
    [['languages/java/rule.xml'], 1],
    [['spec/config.schema.json'], 1],
    [['scripts/typescript/emit.mjs'], 1],
    [['docs/agents-snippet.md'], 1],
    [['core/a/one.mts'], 1],
    [['core/a/one.test.mts'], 0],
    [['docs/a.md'], 0],
  ])('checks the package contents for %o: %d times', (changed, times) => {
    const { effects, packChecks } = recorded(changed);

    coverageCheckExitCode([], {}, effects);

    expect(packChecks).toHaveLength(times);
  });

  it('fails before the changed tests when the package would miss a file', () => {
    const { effects, runs, write } = recorded(['shared/a/texts.json'], [], [], false);

    expect(coverageCheckExitCode([], {}, effects)).toBe(1);
    expect(runs).toEqual([]);
    expect(write).toHaveBeenCalledExactlyOnceWith(
      'coverage check failed: the npm package contents test did not pass\n',
    );
  });

  it('runs the test files named after the base too', () => {
    const { effects, runs } = recorded(['core/a/one.mts']);

    coverageCheckExitCode(['main', 'core/far.test.mts'], {}, effects);

    expect(filters(runs[0]?.args)).toEqual(['core/a/one.test.mts', 'core/far.test.mts']);
  });

  it.each([
    [[false], 'coverage check failed: the tests did not pass\n'],
    [
      [true, false],
      'coverage check failed: add tests beside the reported code, or name the test files that reach it\n',
    ],
  ])('fails when a step fails: %o', (outcomes, message) => {
    const { effects, write } = recorded(['core/a/one.mts'], outcomes);

    expect(coverageCheckExitCode(['main'], {}, effects)).toBe(1);
    expect(write).toHaveBeenCalledExactlyOnceWith(message);
  });
});

describe('the coverage check on a checkout', () => {
  let root: string;

  beforeAll(() => {
    root = project({ 'core/kept.mts': 'one', 'core/gone.mts': 'two' });
    git('init', '-q');
    git('add', '.');
    git('commit', '-qm', 'base');
    writeFileSync(path.join(root, 'core/kept.mts'), 'changed');
    writeFileSync(path.join(root, 'core/new.mts'), 'new');
    git('rm', '-q', 'core/gone.mts');
  });

  function git(...args: string[]): void {
    execFileSync('git', ['-c', 'user.name=t', '-c', 'user.email=t@t', ...args], {
      cwd: root,
      env: { ...process.env, GIT_CONFIG_GLOBAL: '/dev/null', GIT_CONFIG_NOSYSTEM: '1' },
      timeout: GIT_TIMEOUT_MS,
    });
  }

  it('lists what differs from the base and runs commands there', () => {
    const effects = checkoutEffects(root, process.stderr);

    expect(effects.changed('HEAD')).toEqual(['core/kept.mts', 'core/new.mts']);
    expect(effects.filesIn('core')).toEqual(['kept.mts', 'new.mts']);
    expect(effects.passes(['-e', 'process.exit(0)'], process.env)).toBe(true);
    expect(effects.passes(['-e', 'process.exit(1)'], process.env)).toBe(false);
    effects.clear('core');
    expect(existsSync(path.join(root, 'core'))).toBe(false);
  });
});
