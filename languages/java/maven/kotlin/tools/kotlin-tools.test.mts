import { readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../../test-support/temporary-trees.mts';
import { spawnResult } from '../../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../../adapters/typed/java-values.mts';
import { type KotlinModule, resolvedTool } from '../../typed/kotlin-types.mts';
import { lintedRoots } from './kotlin-files.mts';
import { EMPTY_SARIF } from '../../results/empty-sarif.mts';
import { runDetekt } from './kotlin-detekt.mts';
import { runKotlinFormatter } from './kotlin-format.mts';
import { runKotlinPsi } from './kotlin-programs.mts';

const trees = temporaryTrees('nitpicker-kotlin-tools-');
const PINNED = { ktlint: '1', ktfmt: '1', kotlinCompiler: '2.1', detekt: '1', detektKotlin: '2' };
const TOOLS = { detekt: ['/t/detekt.jar'], 'detekt-stdlib': [], 'kotlin-compiler': ['/t/k.jar'] };

afterEach(() => {
  trees.cleanup();
});

function workspace(files: Readonly<Record<string, string>>): {
  basedir: string;
  reportDir: string;
  module: KotlinModule;
} {
  const basedir = trees.tree({ 'reports/.keep': '', ...files });
  return {
    basedir,
    reportDir: path.join(basedir, 'reports'),
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      buildDirectory: path.join(basedir, 'target'),
      sourceRoots: [],
      testSourceRoots: [],
      kotlin: {
        sourceRoots: [path.join(basedir, 'src')],
        testSourceRoots: [],
        allOpen: { annotations: [], presets: [] },
        jdkToolchain: undefined,
      },
    },
  };
}

type Tool = { readonly status?: number; readonly stdout?: string; readonly stderr?: string };

function javaRunning(
  tool: Tool & {
    readonly writes?: string;
    readonly text?: string;
    readonly settings?: string;
  } = {},
) {
  const runs: string[] = [];
  const spawn: JavaSpawn = (_command, args) => {
    if (args.includes('-version')) {
      return spawnResult({
        status: 0,
        stderr: `openjdk version "17"\n${tool.settings ?? '    java.home = /jdk'}\n`,
      });
    }
    const tokens = readFileSync(String(args[0]).slice(1), 'utf8');
    runs.push(tokens);
    if (tool.writes !== undefined) {
      writeFileSync(tool.writes, tool.text ?? 'written');
    }
    return spawnResult({ status: 0, ...tool });
  };
  return { spawn, runs };
}

const SOURCE = { 'src/A.kt': 'class A\n' };
const NOTHING = { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] };

function formatterOptions(
  basedir: string,
  {
    formatter = 'none',
    spawn,
    editorconfig = false,
  }: {
    readonly formatter?: string;
    readonly spawn: JavaSpawn;
    readonly editorconfig?: boolean;
  },
) {
  return {
    projectRoot: basedir,
    toolchains: { projectRoot: basedir, environment: {}, home: basedir, spawn },
    spawn,
    timeoutMs: 1000,
    psiClasses: '',
    formatter,
    ktfmtStyle: 'kotlinlang',
    ktfmtMaxWidth: undefined,
    ktfmtEditorconfig: editorconfig,
    style: { editorconfigs: [] },
    advice: undefined,
    detektLayers: [],
    detektLists: undefined,
  };
}

function detekt(run: ReturnType<typeof workspace>, spawn: JavaSpawn) {
  runDetekt({
    ...run,
    tools: TOOLS,
    classpaths: NOTHING,
    javaClassDirectories: [],
    options: formatterOptions(run.basedir, { spawn }),
  });
}

describe('detekt on a Kotlin module', () => {
  it('writes an empty report without starting java when the module has no Kotlin source', () => {
    const run = workspace({});
    const java = javaRunning();

    detekt(run, java.spawn);

    expect(readFileSync(path.join(run.reportDir, 'detekt.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    expect(java.runs).toEqual([]);
  });

  it.each([0, 2])('keeps the report of a run that exits %i', (status) => {
    const run = workspace(SOURCE);
    const report = path.join(run.reportDir, 'detekt.sarif');

    detekt(run, javaRunning({ status, writes: report }).spawn);

    expect(readFileSync(report, 'utf8')).toBe('written');
  });

  it.each([
    ['exits 1', 1, true],
    ['writes no report', 0, false],
  ])('fails a run that %s', (_name, status, writes) => {
    const run = workspace(SOURCE);
    const report = path.join(run.reportDir, 'detekt.sarif');

    expect(() => {
      detekt(run, javaRunning({ status, ...(writes ? { writes: report } : {}) }).spawn);
    }).toThrow(`detekt failed with exit code ${String(status)}`);
  });

  it('notes a selected toolchain that no toolchains file lists', () => {
    const run = workspace(SOURCE);
    const report = path.join(run.reportDir, 'detekt.sarif');
    const module = {
      ...run.module,
      kotlin: { ...run.module.kotlin, jdkToolchain: { version: '99' } },
    };

    detekt({ ...run, module }, javaRunning({ writes: report }).spawn);

    expect(JSON.parse(readFileSync(path.join(run.reportDir, 'kotlin-notes.json'), 'utf8'))).toEqual(
      [
        'The build selects the JDK toolchain {"version":"99"}, which no toolchains file lists, ' +
          'so detekt resolves JDK types against /jdk',
      ],
    );
  });

  it('asks for a JDK when java names no home', () => {
    const run = workspace(SOURCE);

    expect(() => {
      detekt(run, javaRunning({ settings: '' }).spawn);
    }).toThrow('could not find the JDK home that detekt resolves JDK types against');
  });
});

describe('the Kotlin formatter check', () => {
  function format(formatter: string, { files = SOURCE, tool = {}, editorconfig = false } = {}) {
    const run = workspace(files);
    const report = path.join(run.reportDir, 'ktlint.sarif');
    const java = javaRunning({
      ...tool,
      ...(formatter === 'ktlint' ? { writes: report } : {}),
    });
    const check = () => {
      runKotlinFormatter({
        ...run,
        tools: { ktlint: ['/t/ktlint.jar'], ktfmt: ['/t/ktfmt.jar'] },
        options: formatterOptions(run.basedir, { formatter, spawn: java.spawn, editorconfig }),
      });
      return {
        ktlint: readFileSync(report, 'utf8'),
        ktfmt: readFileSync(path.join(run.reportDir, 'ktfmt.txt'), 'utf8'),
        runs: java.runs.length,
      };
    };
    return check;
  }

  it.each([
    ['with findings', 1],
    ['with no exit status', undefined],
  ])('runs ktlint and keeps the report it wrote when it ends %s', (_name, status) => {
    expect(format('ktlint', { tool: { status } })()).toEqual({
      ktlint: 'written',
      ktfmt: '',
      runs: 1,
    });
  });

  it('fails when ktlint crashed and left an empty report', () => {
    expect(format('ktlint', { tool: { status: 1, text: '' } })).toThrow(
      'ktlint failed with exit code 1',
    );
  });

  it.each([false, true])(
    'lists the files ktfmt would change (editorconfig: %s)',
    (editorconfig) => {
      const tool = { stdout: 'src/B.kt\nsrc/A.kt\nsrc/A.kt\ndone\n' };

      expect(format('ktfmt', { tool, editorconfig })()).toEqual({
        ktlint: EMPTY_SARIF,
        ktfmt: 'src/A.kt\nsrc/B.kt\n',
        runs: 1,
      });
    },
  );

  it('fails when ktfmt cannot format a file', () => {
    const tool = { stderr: 'Error formatting src/A.kt' };

    expect(format('ktfmt', { tool })).toThrow('ktfmt failed with exit code 0');
  });

  it.each([
    ['no formatter is chosen', 'none', SOURCE],
    ['the module has no Kotlin source', 'ktlint', {}],
  ])('writes empty reports without starting java when %s', (_name, formatter, files) => {
    const run = workspace(files);
    const java = javaRunning();

    runKotlinFormatter({
      ...run,
      tools: {},
      options: formatterOptions(run.basedir, { formatter, spawn: java.spawn }),
    });

    expect(readFileSync(path.join(run.reportDir, 'ktfmt.txt'), 'utf8')).toBe('');
    expect(readFileSync(path.join(run.reportDir, 'ktlint.sarif'), 'utf8')).toBe(EMPTY_SARIF);
    expect(java.runs).toEqual([]);
  });
});

describe('the Kotlin structure and facts', () => {
  function psi(files: Readonly<Record<string, string>>) {
    const run = workspace(files);
    const java = javaRunning();
    const classes = path.join(run.basedir, 'classes');
    const analyze = () => {
      runKotlinPsi({
        ...run,
        tools: TOOLS,
        pinned: PINNED,
        classes,
        spawn: java.spawn,
        timeoutMs: 1000,
      });
    };
    return { run, java, analyze };
  }

  it('are empty without Kotlin source', () => {
    const { run, java, analyze } = psi({});

    analyze();

    expect(java.runs).toEqual([]);
    expect(readFileSync(path.join(run.reportDir, 'kotlin-metrics.json'), 'utf8')).toBe(
      '{"functions":[],"files":[]}',
    );
  });

  it('compile the reader once and then run it', () => {
    const { java, analyze } = psi(SOURCE);

    analyze();
    analyze();

    expect(java.runs.map((tokens) => tokens.includes('KotlinPsi.java'))).toEqual([
      true,
      false,
      false,
    ]);
  });
});

describe('the classpath of a Kotlin tool', () => {
  it('is refused when it was not resolved', () => {
    expect(() => resolvedTool({}, 'detekt-stdlib')).toThrow(
      'the detekt-stdlib tool classpath was not resolved',
    );
  });
});

describe('the folders detekt and the formatters read', () => {
  it('are the source folders of a module without test folders', () => {
    expect(lintedRoots({ sourceRoots: ['/m/src'] })).toEqual(['/m/src']);
  });
});
