import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { parseJson, textOf } from '../../../../shared/values/readers.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { fakeJava, sourceModule } from '../__tests__/maven-lint-support.mts';
import { SPOTBUGS_NOTICE } from '../../builds/test-support/engine-writing.mts';
import { runSpotbugs } from './spotbugs-run.mts';
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import { omittedDetectorNames } from '../../builds/spotbugs/detectors/spotbugs-detectors.mts';

const EMPTY_SARIF = '{"version":"2.1.0","runs":[]}';
const roots: string[] = [];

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
  readonly spotbugsRuns: string[][];
  readonly helperRuns: number;
  readonly engineRan: boolean;
  readonly auxiliaryFile: string[] | undefined;
};

type Scenario = {
  readonly configs?: unknown;
  readonly auxClasspath?: (classes: string, basedir: string) => string[];
  readonly compiled?: boolean;
  readonly resources?: readonly string[];
  readonly sources?: boolean;
  readonly generated?: boolean;
  readonly listed?: string;
  readonly engine?: {
    readonly fails: boolean;
    readonly alone: boolean;
    readonly handsBack?: boolean;
    readonly jvm?: boolean;
  };
  readonly leftBecause?: string;
};

function engineScript(file: string, marker: string): void {
  writeFileSync(
    file,
    [
      `#!${process.execPath}`,
      "const fs = require('node:fs');",
      "if (process.env.FAKE_ENGINE_FAILS === 'yes') { process.stderr.write('broken'); process.exit(2); }",
      "const unparsed = process.env.FAKE_ENGINE_HANDS_BACK === 'yes' ? ['/src/A.java'] : [];",
      "const handBacks = unparsed.map((file) => ({ file, rules: ['*'], reason: 'unparsed' }));",
      'fs.writeFileSync(process.argv.at(-1), JSON.stringify({ schemaVersion: 1, findings: [], handBacks }));',
      `fs.writeFileSync(${JSON.stringify(marker)}, 'done');`,
    ].join('\n'),
  );
  chmodSync(file, 0o755);
}

function analyzed(scenario: Scenario = {}): Run {
  const basedir = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-run-'));
  roots.push(basedir);
  fakeJava(basedir, '-output');
  mkdirSync(path.join(basedir, 'jdk/jmods'), { recursive: true });
  vi.stubEnv('HOME', basedir);
  vi.stubEnv('XDG_CACHE_HOME', path.join(basedir, 'cache'));
  const source = path.join(basedir, 'src');
  const classes = path.join(basedir, 'target/classes');
  mkdirSync(source, { recursive: true });
  mkdirSync(classes, { recursive: true });
  if (scenario.sources !== false) {
    writeFileSync(path.join(source, 'A.java'), 'class A {}');
  }
  if (scenario.compiled !== false) {
    writeFileSync(path.join(classes, 'A.class'), '');
  }
  for (const resource of scenario.resources ?? []) {
    mkdirSync(path.dirname(path.join(classes, resource)), { recursive: true });
    writeFileSync(path.join(classes, resource), '');
  }
  if (scenario.generated === true) {
    mkdirSync(path.join(basedir, 'target/generated-sources/annotations'), { recursive: true });
  }
  const reportDir = path.join(basedir, 'report');
  mkdirSync(reportDir);
  const marker = path.join(basedir, 'engine-ran');
  const engineFile = path.join(basedir, 'engine');
  engineScript(engineFile, marker);
  const spotbugsRuns: string[][] = [];
  let helperRuns = 0;
  const spawn: JavaSpawn = (command, args) => {
    const first = args[0] ?? '';
    if (!first.startsWith('@')) {
      return spawnResult({
        status: 0,
        stderr: 'java.vendor = Test\njava.version = 21\n',
      });
    }
    const tokens = readFileSync(first.slice(1), 'utf8')
      .split('\n')
      .map((line) => textOf(parseJson(line)));
    if (path.basename(command).startsWith('javac')) {
      return spawnResult({ status: 0 });
    }
    const helper = tokens.indexOf('GeneratedClasses');
    if (helper >= 0) {
      helperRuns += 1;
      writeFileSync(tokens[helper + 1] ?? '', scenario.listed ?? '');
      return spawnResult({ status: 0 });
    }
    spotbugsRuns.push(tokens);
    writeFileSync(tokens[tokens.indexOf('-output') + 1] ?? '', '{}');
    return spawnResult({ status: 0 });
  };
  runSpotbugs({
    module: sourceModule({ basedir, outputDirectory: classes, sourceRoots: [source] }),
    reportDir,
    tools: { spotbugs: ['spotbugs.jar'], spotbugsPlugins: ['plugin.jar'] },
    configs: scenario.configs ?? {},
    spawn,
    leftBecause: scenario.leftBecause,
    ...(scenario.auxClasspath === undefined
      ? {}
      : { auxClasspath: scenario.auxClasspath(classes, basedir) }),
    ...(scenario.engine === undefined
      ? {}
      : {
          engine: {
            compileClasspath: [],
            environment: {
              JAVA_HOME: path.join(basedir, 'jdk'),
              NITPICKER_ENGINE: engineFile,
              NITPICKER_SPOTBUGS_JVM: scenario.engine.jvm === false ? '' : '1',
              FAKE_ENGINE_FAILS: scenario.engine.fails ? 'yes' : 'no',
              FAKE_ENGINE_HANDS_BACK: scenario.engine.handsBack === true ? 'yes' : 'no',
              ...(scenario.engine.alone
                ? { NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' }
                : {}),
            },
          },
        }),
  });
  const auxiliary = path.join(reportDir, 'spotbugs-aux-classpath.txt');
  return {
    basedir,
    classes,
    reportDir,
    spotbugsRuns,
    helperRuns,
    engineRan: existsSync(marker),
    auxiliaryFile: existsSync(auxiliary) ? readFileSync(auxiliary, 'utf8').split('\n') : undefined,
  };
}

function valueAfter(tokens: readonly string[] | undefined, flag: string): string | undefined {
  const at = tokens?.indexOf(flag) ?? -1;
  return at < 0 ? undefined : tokens?.[at + 1];
}

function reportOf(run: Run): string {
  return readFileSync(path.join(run.reportDir, 'spotbugs.sarif'), 'utf8');
}

function noticeOf(run: Run): unknown {
  return parseJson(readFileSync(path.join(run.reportDir, 'engine-notice-spotbugs.json'), 'utf8'));
}

describe.skipIf(process.platform === 'win32')('runSpotbugs', () => {
  it('writes an empty report without starting SpotBugs when nothing was compiled', () => {
    const run = analyzed({ compiled: false, generated: true, listed: 'A.class\n' });

    expect(run.spotbugsRuns).toEqual([]);
    expect(run.helperRuns).toBe(0);
    expect(reportOf(run)).toBe(EMPTY_SARIF);
  });

  it('starts neither SpotBugs nor an engine for an output directory of resources and archives alone', () => {
    const run = analyzed({
      compiled: false,
      sources: false,
      resources: ['META-INF/LICENSE', 'plugins/bundled.jar'],
      engine: { fails: false, alone: false },
    });

    expect(run.spotbugsRuns).toEqual([]);
    expect(run.engineRan).toBe(false);
    expect(reportOf(run)).toBe(EMPTY_SARIF);
    expect(existsSync(path.join(run.reportDir, 'engine-notice-spotbugs.json'))).toBe(false);
  });

  it('still says why the engine left a module whose Java sources have no class file', () => {
    const run = analyzed({
      compiled: false,
      resources: ['application.properties'],
      engine: { fails: false, alone: false },
    });

    expect(noticeOf(run)).toEqual({
      ...SPOTBUGS_NOTICE,
      reason: `it found no class file for ${path.join(run.basedir, 'src', 'A.java')}`,
      failed: false,
      ranInstead: true,
    });
  });

  it('runs SpotBugs for a class in a package folder of the output directory', () => {
    const run = analyzed({ compiled: false, resources: ['example/app/A.class'] });

    expect(run.spotbugsRuns).toHaveLength(1);
  });

  it('hands SpotBugs the whole output directory and no auxiliary file when there is nothing to add', () => {
    const run = analyzed();

    expect(run.spotbugsRuns).toHaveLength(1);
    const [tokens] = run.spotbugsRuns;
    expect(valueAfter(tokens, '-analyzeFromFile')).toBeUndefined();
    expect(tokens).not.toContain('-auxclasspathFromFile');
    expect(tokens?.at(-1)).toBe(run.classes);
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
    expect(valueAfter(run.spotbugsRuns[0], '-auxclasspathFromFile')).toBe(
      path.join(run.reportDir, 'spotbugs-aux-classpath.txt'),
    );
  });

  it('analyzes the listed hand-written classes and puts the output directory on the auxiliary classpath', () => {
    const run = analyzed({ generated: true, listed: 'A.class\n' });

    expect(run.helperRuns).toBe(1);
    expect(valueAfter(run.spotbugsRuns[0], '-analyzeFromFile')).toBe(
      path.join(run.reportDir, 'spotbugs-targets.txt'),
    );
    expect(run.auxiliaryFile).toEqual([run.classes]);
    expect(valueAfter(run.spotbugsRuns[0], '-auxclasspathFromFile')).toBe(
      path.join(run.reportDir, 'spotbugs-aux-classpath.txt'),
    );
  });

  it('does not list hand-written classes when the project opted into analyzing generated code', () => {
    const run = analyzed({
      generated: true,
      listed: 'A.class\n',
      configs: { generated: { analyze: true } },
    });

    expect(run.helperRuns).toBe(0);
    expect(valueAfter(run.spotbugsRuns[0], '-analyzeFromFile')).toBeUndefined();
    expect(run.spotbugsRuns[0]?.at(-1)).toBe(run.classes);
  });

  describe('when the engine runs beside SpotBugs', () => {
    function between(tokens: readonly string[] | undefined, from: string, to: string): string[] {
      const start = tokens?.indexOf(from) ?? 0;
      return (tokens ?? []).slice(start, tokens?.indexOf(to, start));
    }

    it('runs a project without SpotBugs settings at -low, keeping only the chosen low-priority patterns', () => {
      const run = analyzed({ engine: { fails: false, alone: false } });

      expect(between(run.spotbugsRuns[0], '-effort:default', '-sarif')).toEqual([
        '-effort:default',
        '-low',
        '-exclude',
        path.join(GRADLE_DIRECTORY, 'security', 'low-priority.xml'),
      ]);
    });

    it('hands SpotBugs the engine arguments after the plugin list and before the exclude filter', () => {
      const run = analyzed({ engine: { fails: false, alone: false } });

      expect(run.spotbugsRuns).toHaveLength(1);
      expect(between(run.spotbugsRuns[0], '-pluginList', '-exclude')).toEqual([
        '-pluginList',
        'plugin.jar',
        '-omitVisitors',
        expect.any(String),
      ]);
    });

    it('starts no SpotBugs beside a working engine by default', () => {
      const run = analyzed({ engine: { fails: false, alone: false, jvm: false } });

      expect(run.engineRan).toBe(true);
      expect(run.spotbugsRuns).toEqual([]);
    });

    it('runs SpotBugs once, without the engine detectors, when the engine failed', () => {
      const run = analyzed({ engine: { fails: true, alone: false } });

      expect(run.spotbugsRuns).toHaveLength(1);
      expect(between(run.spotbugsRuns[0], '-pluginList', '-exclude')).not.toEqual([
        '-pluginList',
        'plugin.jar',
        '-omitVisitors',
        omittedDetectorNames([]).join(','),
      ]);
    });

    it('runs SpotBugs again with only the deliberate drops when the engine hands the module back', () => {
      const run = analyzed({ engine: { fails: false, alone: false, handsBack: true } });

      expect(run.spotbugsRuns).toHaveLength(2);
      expect(between(run.spotbugsRuns[1], '-pluginList', '-exclude')).toEqual([
        '-pluginList',
        'plugin.jar',
        '-omitVisitors',
        omittedDetectorNames([]).join(','),
      ]);
    });

    it('runs SpotBugs once with only the deliberate drops when an engine that ran alone hands back', () => {
      const run = analyzed({ engine: { fails: false, alone: true, handsBack: true } });

      expect(run.spotbugsRuns).toHaveLength(1);
      expect(between(run.spotbugsRuns[0], '-pluginList', '-exclude')).toEqual([
        '-pluginList',
        'plugin.jar',
        '-omitVisitors',
        omittedDetectorNames([]).join(','),
      ]);
    });

    it('runs no SpotBugs when an engine that ran alone failed', () => {
      const run = analyzed({ engine: { fails: true, alone: true } });

      expect(run.spotbugsRuns).toEqual([]);
    });

    it('does not start an engine when the project declares its own SpotBugs arguments', () => {
      const run = analyzed({
        engine: { fails: false, alone: false },
        configs: { spotbugs: { arguments: ['-effort:max'] } },
      });

      expect(run.engineRan).toBe(false);
      expect(between(run.spotbugsRuns[0], '-effort:max', '-pluginList')).toEqual([
        '-effort:max',
        '-sarif',
      ]);
      expect(between(run.spotbugsRuns[0], '-pluginList', '-exclude')).toEqual([
        '-pluginList',
        'plugin.jar',
      ]);
      expect(noticeOf(run)).toEqual({
        ...SPOTBUGS_NOTICE,
        reason: 'the run uses SpotBugs settings of the project',
        failed: false,
        ranInstead: true,
      });
    });

    it('notes the reason the caller gives and starts no engine', () => {
      const run = analyzed({
        engine: { fails: false, alone: false },
        leftBecause: 'of the weather',
      });

      expect(run.engineRan).toBe(false);
      expect(run.spotbugsRuns).toHaveLength(1);
      expect(noticeOf(run)).toEqual({
        ...SPOTBUGS_NOTICE,
        reason: 'of the weather',
        failed: false,
        ranInstead: true,
      });
    });
  });

  describe('when every class comes from generated code', () => {
    it('writes an empty report without starting SpotBugs or an engine', () => {
      const run = analyzed({ generated: true });

      expect(run.spotbugsRuns).toEqual([]);
      expect(run.engineRan).toBe(false);
      expect(reportOf(run)).toBe(EMPTY_SARIF);
    });

    it('waits for an engine that runs beside SpotBugs before writing the empty report', () => {
      const run = analyzed({ generated: true, engine: { fails: false, alone: false } });

      expect(run.engineRan).toBe(true);
      expect(run.spotbugsRuns).toEqual([]);
      expect(reportOf(run)).toBe(EMPTY_SARIF);
    });

    it('writes the empty report when an engine that ran alone hands back nothing to analyze', () => {
      const run = analyzed({
        generated: true,
        engine: { fails: false, alone: true, handsBack: true },
      });

      expect(run.engineRan).toBe(true);
      expect(run.spotbugsRuns).toEqual([]);
      expect(reportOf(run)).toBe(EMPTY_SARIF);
    });

    it('writes an empty SpotBugs report for an engine that already failed alone', () => {
      const run = analyzed({ generated: true, engine: { fails: true, alone: true } });

      expect(run.spotbugsRuns).toEqual([]);
      expect(parseJson(reportOf(run))).toEqual({
        version: '2.1.0',
        runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results: [] }],
      });
    });
  });
});
