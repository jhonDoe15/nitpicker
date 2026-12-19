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
import { GRADLE_DIRECTORY } from '../../catalog/java-build.mts';
import {
  DROPPED_EXCLUDE_FILE,
  omittedDetectorNames,
} from '../../builds/spotbugs/detectors/spotbugs-detectors.mts';
import { runSpotbugs } from '../maven-lint.mts';
import { parseJson, textsOf } from '../../../../shared/values/readers.mts';
import { classFile } from '../test-support/class-constants.mts';
import { sourceModule } from '../__tests__/maven-lint-support.mts';

const EMPTY_SARIF = JSON.stringify({
  version: '2.1.0',
  runs: [{ tool: { driver: { name: 'SpotBugs', rules: [] } }, results: [] }],
});
const roots: string[] = [];

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function script(file: string, lines: readonly string[]): string {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, [`#!${process.execPath}`, ...lines].join('\n'));
  chmodSync(file, 0o755);
  return file;
}

// A SpotBugs that records the arguments of every run and writes its report, and an engine that
// writes an empty report or, when asked, fails.
function runWith(
  engineFails: boolean,
  extraEnvironment: Record<string, string> = {},
  addSources?: (source: string, classes: string) => void,
): { readonly runs: string[][]; readonly reportDir: string; readonly external: string } {
  const basedir = mkdtempSync(path.join(tmpdir(), 'nitpicker-spotbugs-engine-run-'));
  roots.push(basedir);
  const java = path.join(basedir, 'jdk/bin/java');
  const log = path.join(basedir, 'runs.jsonl');
  script(java, [
    "const fs = require('node:fs');",
    "const lines = fs.readFileSync(process.argv[2].slice(1), 'utf8').split('\\n');",
    'const args = lines.map((line) => JSON.parse(line));',
    `fs.appendFileSync(${JSON.stringify(log)}, JSON.stringify(args) + '\\n');`,
    "fs.writeFileSync(args[args.indexOf('-output') + 1], '{}');",
  ]);
  mkdirSync(path.join(basedir, 'jdk/jmods'), { recursive: true });
  const engine = script(path.join(basedir, 'engine'), [
    "const fs = require('node:fs');",
    "if (process.env.FAKE_ENGINE_FAILS === 'yes') { process.stderr.write('broken'); process.exit(2); }",
    'fs.writeFileSync(process.argv.at(-1), JSON.stringify({ findings: [], syntaxErrorFiles: [] }));',
  ]);
  const source = path.join(basedir, 'src');
  const classes = path.join(basedir, 'target/classes');
  mkdirSync(source, { recursive: true });
  mkdirSync(classes, { recursive: true });
  writeFileSync(path.join(source, 'A.java'), 'class A {}');
  writeFileSync(path.join(classes, 'A.class'), '');
  addSources?.(source, classes);
  // A class directory stands in for an external jar: an empty file would read as a jar of unknown content.
  const external = path.join(basedir, 'repository/lib-classes');
  mkdirSync(external, { recursive: true });
  const reportDir = path.join(basedir, 'report');
  mkdirSync(reportDir);
  vi.stubEnv('JAVA_HOME', path.join(basedir, 'jdk'));
  runSpotbugs({
    module: sourceModule({ basedir, outputDirectory: classes, sourceRoots: [source] }),
    reportDir,
    tools: { spotbugs: ['spotbugs.jar'], spotbugsPlugins: ['plugin.jar'] },
    configs: {},
    engine: {
      compileClasspath: [external],
      environment: {
        JAVA_HOME: path.join(basedir, 'jdk'),
        NITPICKER_ENGINE: engine,
        FAKE_ENGINE_FAILS: engineFails ? 'yes' : 'no',
        ...extraEnvironment,
      },
    },
  });
  const recorded = existsSync(log) ? readFileSync(log, 'utf8').trim() : '';
  const runs = recorded === '' ? [] : recorded.split('\n').map((line) => textsOf(parseJson(line)));
  return { runs, reportDir, external };
}

function expectFallback(args: readonly string[] = [], reportDir: string): void {
  expect(args.slice(args.indexOf('-pluginList'), args.indexOf('-output'))).toStrictEqual([
    '-pluginList',
    'plugin.jar',
    '-omitVisitors',
    omittedDetectorNames([]).join(','),
    '-exclude',
    path.join(reportDir, DROPPED_EXCLUDE_FILE),
    '-exclude',
    path.join(GRADLE_DIRECTORY, 'security', 'exclude.xml'),
  ]);
}

describe.skipIf(process.platform === 'win32')('runSpotbugs with the engine', () => {
  it('starts SpotBugs while the engine runs, omitting the detectors the engine took over after the plugin list', () => {
    const { runs, reportDir } = runWith(false);

    expect(runs).toHaveLength(1);
    const [first = []] = runs;
    expect(first[first.indexOf('-pluginList') + 2]).toBe('-omitVisitors');
    expect(first.filter((argument) => argument.endsWith('spotbugs-engine-exclude.xml'))).toEqual([
      path.join(reportDir, 'spotbugs-engine-exclude.xml'),
    ]);
    expect(readFileSync(path.join(reportDir, 'spotbugs-engine.sarif'), 'utf8')).toBe(EMPTY_SARIF);
  });

  it('hands the engine the whole compile class path and the SpotBugs view of it, empty for a single module', () => {
    const { reportDir, external } = runWith(false);

    expect(readFileSync(path.join(reportDir, 'spotbugs-engine-classpath.txt'), 'utf8')).toBe(
      external,
    );
    expect(readFileSync(path.join(reportDir, 'spotbugs-engine-visible.txt'), 'utf8')).toBe('');
  });

  it('runs SpotBugs again with only the deliberate drops when the engine fails', () => {
    const { runs, reportDir } = runWith(true);

    expect(runs).toHaveLength(2);
    expect(runs[0]).toContain(path.join(reportDir, 'spotbugs-engine-exclude.xml'));
    expectFallback(runs[1], reportDir);
  });

  it('keeps the whole module on the engine when Loggers.java declares only Sample', () => {
    const { runs, reportDir } = runWith(
      false,
      { NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' },
      (source, classes) => {
        mkdirSync(path.join(source, 'demo'));
        mkdirSync(path.join(classes, 'demo'));
        writeFileSync(path.join(source, 'demo/Loggers.java'), 'package demo; class Sample {}');
        writeFileSync(
          path.join(classes, 'demo/Sample.class'),
          classFile({ sourceFile: 'Loggers.java' }),
        );
      },
    );

    const source = path.resolve(reportDir, '../src');
    expect(runs).toEqual([]);
    expect(readFileSync(path.join(reportDir, 'spotbugs-engine-sources.txt'), 'utf8')).toBe(
      [path.join(source, 'A.java'), path.join(source, 'demo/Loggers.java'), ''].join('\n'),
    );
  });

  it('starts no SpotBugs when the engine covers every enabled detector', () => {
    const { runs, reportDir } = runWith(false, {
      NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow',
    });

    expect(runs).toEqual([]);
    expect(readFileSync(path.join(reportDir, 'spotbugs.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    expect(readFileSync(path.join(reportDir, 'spotbugs-engine.sarif'), 'utf8')).toBe(EMPTY_SARIF);
  });

  it('runs SpotBugs once with only the deliberate drops when the engine ran alone and failed', () => {
    const { runs, reportDir } = runWith(true, { NITPICKER_SPOTBUGS_DETECTORS: 'ConstructorThrow' });

    expect(runs).toHaveLength(1);
    expectFallback(runs[0], reportDir);
  });
});
