import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { parseJson, textsOf } from '../../../../shared/values/readers.mts';
import type { SpotbugsEngineStart } from '../../builds/spotbugs/spotbugs-engine.mts';
import { sourceModule, fakeJava } from '../__tests__/maven-lint-support.mts';
import type { SpotbugsTargets } from '../generated/spotbugs-targets.mts';
import { runSpotbugs } from './spotbugs-run.mts';

const plan = vi.hoisted(() => ({
  targets: undefined as { list: string; empty: boolean } | undefined,
  started: undefined as SpotbugsEngineStart | undefined,
  targetRequests: 0,
}));

vi.mock('../generated/spotbugs-targets.mts', () => ({
  handWrittenClasses: (): SpotbugsTargets | undefined => {
    plan.targetRequests += 1;
    return plan.targets;
  },
}));
vi.mock('./spotbugs-engine-plan.mts', () => ({
  startSpotbugsEngine: (): SpotbugsEngineStart | undefined => plan.started,
}));

const EMPTY_SARIF = '{"version":"2.1.0","runs":[]}';
const roots: string[] = [];

beforeEach(() => {
  plan.targets = undefined;
  plan.started = undefined;
  plan.targetRequests = 0;
});

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

type Run = {
  readonly basedir: string;
  readonly classes: string;
  readonly reportDir: string;
  readonly arguments: readonly string[] | undefined;
  readonly auxiliaryFile: string[] | undefined;
};

function engineStart(
  alone: boolean,
  finishes: boolean,
  engineArguments: readonly string[] = [],
): { start: SpotbugsEngineStart; finished: () => number } {
  let finished = 0;
  return {
    start: {
      arguments: engineArguments,
      alone,
      finish: () => {
        finished += 1;
        return finishes;
      },
    },
    finished: () => finished,
  };
}

function analyzed(
  extra: {
    configs?: unknown;
    auxClasspath?: (classes: string, basedir: string) => string[];
    compiled?: boolean;
  } = {},
): Run {
  const basedir = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-run-'));
  roots.push(basedir);
  fakeJava(basedir, '-output');
  const classes = path.join(basedir, 'target/classes');
  mkdirSync(classes, { recursive: true });
  if (extra.compiled !== false) {
    writeFileSync(path.join(classes, 'A.class'), '');
  }
  const reportDir = path.join(basedir, 'report');
  mkdirSync(reportDir);
  runSpotbugs({
    module: sourceModule({ basedir, outputDirectory: classes }),
    reportDir,
    tools: { spotbugs: ['spotbugs.jar'], spotbugsPlugins: ['plugin.jar'] },
    configs: extra.configs ?? {},
    ...(extra.auxClasspath === undefined
      ? {}
      : { auxClasspath: extra.auxClasspath(classes, basedir) }),
  });
  const argumentsFile = path.join(basedir, 'arguments.json');
  const auxiliary = path.join(reportDir, 'spotbugs-aux-classpath.txt');
  return {
    basedir,
    classes,
    reportDir,
    arguments: existsSync(argumentsFile)
      ? textsOf(parseJson(readFileSync(argumentsFile, 'utf8')))
      : undefined,
    auxiliaryFile: existsSync(auxiliary) ? readFileSync(auxiliary, 'utf8').split('\n') : undefined,
  };
}

function valueAfter(run: Run, flag: string): string | undefined {
  const at = run.arguments?.indexOf(flag) ?? -1;
  return at < 0 ? undefined : run.arguments?.[at + 1];
}

describe.skipIf(process.platform === 'win32')('runSpotbugs', () => {
  it('writes an empty report without starting SpotBugs when nothing was compiled', () => {
    plan.targets = { list: '/listed/classes.txt', empty: false };

    const run = analyzed({ compiled: false });

    expect(run.arguments).toBeUndefined();
    expect(plan.targetRequests).toBe(0);
    expect(readFileSync(path.join(run.reportDir, 'spotbugs.sarif'), 'utf8')).toBe(EMPTY_SARIF);
  });

  it('hands SpotBugs the whole output directory and no auxiliary file when there is nothing to add', () => {
    const run = analyzed();

    expect(valueAfter(run, '-analyzeFromFile')).toBeUndefined();
    expect(run.arguments).not.toContain('-auxclasspathFromFile');
    expect(run.arguments).toContain(run.classes);
    expect(run.auxiliaryFile).toEqual(['']);
  });

  it('keeps only auxiliary entries that exist and are not the analyzed output', () => {
    const run = analyzed({
      auxClasspath: (classes, basedir) => {
        const library = path.join(basedir, 'lib.jar');
        writeFileSync(library, '');
        return [classes, path.join(basedir, 'missing.jar'), library];
      },
    });

    expect(run.auxiliaryFile).toEqual([path.join(run.basedir, 'lib.jar')]);
    expect(valueAfter(run, '-auxclasspathFromFile')).toBe(
      path.join(run.reportDir, 'spotbugs-aux-classpath.txt'),
    );
  });

  it('analyzes the listed hand-written classes and puts the output directory on the auxiliary classpath', () => {
    plan.targets = { list: '/listed/classes.txt', empty: false };

    const run = analyzed();

    expect(valueAfter(run, '-analyzeFromFile')).toBe('/listed/classes.txt');
    expect(run.auxiliaryFile).toEqual([run.classes]);
    expect(valueAfter(run, '-auxclasspathFromFile')).toBe(
      path.join(run.reportDir, 'spotbugs-aux-classpath.txt'),
    );
  });

  it('does not list hand-written classes when the project opted into analyzing generated code', () => {
    plan.targets = { list: '/listed/classes.txt', empty: false };

    const run = analyzed({ configs: { generated: { analyze: true } } });

    expect(plan.targetRequests).toBe(0);
    expect(valueAfter(run, '-analyzeFromFile')).toBeUndefined();
    expect(run.arguments).toContain(run.classes);
  });

  describe('when the engine runs beside SpotBugs', () => {
    it('hands SpotBugs the engine arguments after the plugin list and before the exclude filter', () => {
      plan.started = engineStart(false, true, ['-omitVisitors', 'Covered']).start;

      const run = analyzed();

      expect(run.arguments).toEqual(
        expect.arrayContaining(['-pluginList', 'plugin.jar', '-omitVisitors', 'Covered']),
      );
      expect(run.arguments?.indexOf('-omitVisitors')).toBeGreaterThan(
        run.arguments?.indexOf('-pluginList') ?? Number.MAX_SAFE_INTEGER,
      );
      expect(run.arguments?.indexOf('-omitVisitors')).toBeLessThan(
        run.arguments?.indexOf('-exclude') ?? -1,
      );
    });

    it('runs SpotBugs again without the engine arguments when the engine failed', () => {
      const failing = engineStart(false, false, ['-omitVisitors', 'Covered']);
      plan.started = failing.start;

      const run = analyzed();

      expect(failing.finished()).toBe(1);
      expect(run.arguments).not.toContain('-omitVisitors');
      expect(run.arguments).toContain('-pluginList');
    });

    it('does not start an engine when the project declares its own SpotBugs arguments', () => {
      const unused = engineStart(false, true, ['-omitVisitors', 'Covered']);
      plan.started = unused.start;

      const run = analyzed({ configs: { spotbugs: { arguments: ['-effort:max'] } } });

      expect(unused.finished()).toBe(0);
      expect(run.arguments).toContain('-effort:max');
      expect(run.arguments).not.toContain('-omitVisitors');
    });
  });

  describe('when every class comes from generated code', () => {
    function emptied(started: { start: SpotbugsEngineStart } | undefined): Run {
      plan.targets = { list: '/listed/classes.txt', empty: true };
      plan.started = started?.start;
      return analyzed();
    }

    it('writes an empty report without starting SpotBugs or an engine', () => {
      const run = emptied(undefined);

      expect(run.arguments).toBeUndefined();
      expect(readFileSync(path.join(run.reportDir, 'spotbugs.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    });

    it('waits for an engine that runs beside SpotBugs before writing the empty report', () => {
      const beside = engineStart(false, true);

      const run = emptied(beside);

      expect(beside.finished()).toBe(1);
      expect(run.arguments).toBeUndefined();
      expect(readFileSync(path.join(run.reportDir, 'spotbugs.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    });

    it('does not wait again for an engine that already failed alone', () => {
      const alone = engineStart(true, false);

      const run = emptied(alone);

      expect(alone.finished()).toBe(1);
      expect(run.arguments).toBeUndefined();
      expect(readFileSync(path.join(run.reportDir, 'spotbugs.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    });
  });
});
