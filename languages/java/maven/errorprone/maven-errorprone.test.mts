import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { useTempProjects } from '../../../../shared/test-support/temp-projects.mts';
import { spawnResult } from '../../adapters/test-support/spawn-result.mts';
import type { JavaSpawn } from '../../adapters/typed/java-values.mts';
import { errorProneFamilies } from './errorprone-families.mts';
import { writeArguments } from './errorprone-arguments.mts';
import {
  finishErrorProne,
  prepareErrorProne,
  processorOutput,
  processorPath,
  runErrorProne,
  runnerFlags,
} from './maven-errorprone.mts';

const NOW = 1_000_000;
const LEVEL = { release: undefined, source: undefined, target: undefined };
const projectWith = useTempProjects('nitpicker-maven-errorprone-');

function contextFor(files: Readonly<Record<string, string>>, version: string) {
  const basedir = projectWith(files);
  const probes: string[] = [];
  const spawn: JavaSpawn = (command) => {
    probes.push(command);
    return spawnResult({ status: 0, stdout: '', stderr: version });
  };
  const context = {
    module: {
      basedir,
      outputDirectory: path.join(basedir, 'target/classes'),
      testOutputDirectory: path.join(basedir, 'target/test-classes'),
      sourceRoots: [path.join(basedir, 'src/main/java')],
      testSourceRoots: [],
      compiler: {},
    },
    reportDir: path.join(basedir, 'target/nitpicker'),
    tools: { errorprone: [] },
    classpaths: { mainCompile: [], mainRuntime: [], testCompile: [], testRuntime: [] },
    configs: {},
    spawn,
    environment: { PATH: '' },
  };
  return { context, probes };
}

const MODULAR = {
  'src/main/java/module-info.java': 'module demo {}',
  'src/main/java/demo/A.java': 'package demo; class A {}',
};
const UNREADABLE = 'no version here';

describe('runErrorProne', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  it('tries a modular project again on the class path once, and a plain one only once', () => {
    const modular = contextFor(MODULAR, UNREADABLE);
    const plain = contextFor(
      { 'src/main/java/demo/A.java': 'package demo; class A {}' },
      UNREADABLE,
    );

    expect(() => {
      runErrorProne(modular.context);
    }).toThrow(/could not read the version/u);
    expect(() => {
      runErrorProne(plain.context);
    }).toThrow(/could not read the version/u);
    expect(plain.probes).toHaveLength(1);
    expect(modular.probes).toHaveLength(2 * plain.probes.length);
  });

  it('writes an empty report for a module without Java sources', () => {
    const { context, probes } = contextFor({}, UNREADABLE);
    mkdirSync(context.reportDir, { recursive: true });

    runErrorProne(context);

    expect(probes).toEqual([]);
    expect(readFileSync(path.join(context.reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });

  it('skips a modular project without trying again when no JDK fits', () => {
    const { context, probes } = contextFor(
      { ...MODULAR, 'project-jdk/bin/java': '', 'installed-jdk/bin/java': '' },
      'openjdk version "11.0.2" 2019-01-15',
    );
    const projectJdk = path.join(context.module.basedir, 'project-jdk');
    const installedJdk = path.join(context.module.basedir, 'installed-jdk');
    vi.stubEnv('JAVA_HOME', projectJdk);

    runErrorProne({
      ...context,
      environment: { ...context.environment, JAVA_HOME_11_X64: installedJdk },
    });

    const projectJava = path.join(projectJdk, 'bin', 'java');
    expect(probes.filter((command) => command === projectJava)).toEqual([projectJava]);
    expect(probes).toContain(path.join(installedJdk, 'bin', 'java'));
    expect(existsSync(path.join(context.reportDir, 'errorprone-skipped.txt'))).toBe(true);
    expect(readFileSync(path.join(context.reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });
});

describe('errorProneFamilies', () => {
  it('tries a modular project again on the class path once, and a plain one only once', () => {
    const modular = contextFor(MODULAR, UNREADABLE);
    const plain = contextFor(
      { 'src/main/java/demo/A.java': 'package demo; class A {}' },
      UNREADABLE,
    );

    expect(() => errorProneFamilies(modular.context)).toThrow(/could not read the version/u);
    expect(() => errorProneFamilies(plain.context)).toThrow(/could not read the version/u);
    expect(modular.probes).toHaveLength(2 * plain.probes.length);
  });

  it('has no families and an empty report for a module without Java sources', () => {
    const { context } = contextFor({}, UNREADABLE);
    mkdirSync(context.reportDir, { recursive: true });
    const { families, finish } = errorProneFamilies(context);
    finish();

    expect(families).toEqual([]);
    expect(readFileSync(path.join(context.reportDir, 'errorprone.json'), 'utf8')).toBe('[]\n');
  });
});

describe('runnerFlags', () => {
  it('runs a worker per tool slot on the memory of two slots, until half a minute before the limit', () => {
    expect(runnerFlags(600_000, { slots: 4, now: NOW })).toEqual([
      '-Dnitpicker.errorprone.workers=4',
      '-XX:MaxRAMPercentage=37.5',
      '-XX:GCTimeRatio=4',
      '-Dnitpicker.errorprone.deadline=1570000',
    ]);
  });

  it('takes the memory of one slot when other modules are checked at the same time', () => {
    expect(runnerFlags(0, { slots: 4, besideModules: true })).toEqual([
      '-Dnitpicker.errorprone.workers=4',
      '-XX:MaxRAMPercentage=18.8',
      '-XX:GCTimeRatio=4',
    ]);
  });

  it.each([[0], [30_000], [Number.POSITIVE_INFINITY]])(
    'leaves the deadline out for a limit of %d ms',
    (timeoutMs) => {
      expect(runnerFlags(timeoutMs, { slots: 1, now: NOW })).toEqual([
        '-Dnitpicker.errorprone.workers=1',
        '-XX:MaxRAMPercentage=75.0',
        '-XX:GCTimeRatio=4',
      ]);
    },
  );
});

describe('processorOutput', () => {
  const work = path.resolve('work');
  const basedir = path.join(work, 'app');
  const module = { basedir, outputDirectory: path.join(basedir, 'target', 'classes') };

  it("takes the compiler plugin's folders, relative ones from the module folder", () => {
    const compiler = {
      generatedSources: path.join(work, 'gen'),
      test: { compilerArgs: [], ...LEVEL, generatedSources: 'gen-tests' },
    };

    expect(processorOutput(module, compiler, 'main')).toBe(compiler.generatedSources);
    expect(processorOutput(module, compiler, 'test')).toBe(path.join(basedir, 'gen-tests'));
  });

  it("falls back to Maven's default folders next to the class folder", () => {
    expect(processorOutput(module, { test: undefined }, 'main')).toBe(
      path.join(basedir, 'target', 'generated-sources', 'annotations'),
    );
    expect(processorOutput(module, { test: undefined }, 'test')).toBe(
      path.join(basedir, 'target', 'generated-test-sources', 'test-annotations'),
    );
  });
});

describe('writeArguments', () => {
  const compiler = {
    compilerArgs: ['-parameters'],
    ...LEVEL,
    encoding: undefined,
    proc: undefined,
    processorPaths: undefined,
    test: undefined,
  };

  function written(
    files: Readonly<Record<string, string>>,
    options: (root: string) => Record<string, unknown>,
  ): string[] {
    const root = projectWith(files);
    const [file] = writeArguments(path.join(root, 'work'), {
      name: 'main-1',
      roots: [],
      sources: ['A.java'],
      compiler,
      classpath: [],
      own: [],
      test: false,
      modular: false,
      processors: [],
      flags: [],
      skipRoots: undefined,
      processorOutput: 'out',
      ...options(root),
    });
    return readFileSync(file ?? '', 'utf8').split('\n');
  }

  it('writes nothing for a set without sources', () => {
    const root = projectWith({});
    const set = {
      name: 'main-1',
      roots: [],
      sources: [],
      compiler,
      classpath: [],
      own: [],
      test: false,
      modular: false,
      processors: [],
      flags: [],
      skipRoots: undefined,
      processorOutput: 'out',
    };

    expect(writeArguments(path.join(root, 'work'), set)).toEqual([]);
  });

  it('writes the release, encoding, flags, generated roots and test mark of the set', () => {
    const lines = written({}, () => ({
      compiler: { ...compiler, release: '17', encoding: 'UTF-8' },
      flags: ['-Xep:Foo:OFF'],
      skipRoots: ['gen'],
      test: true,
    }));

    expect(lines.slice(lines.indexOf('--project-arg=-parameters'))).toEqual([
      '--project-arg=-parameters',
      '--release=17',
      '-encoding',
      'UTF-8',
      '--errorprone-flag=-Xep:Foo:OFF',
      '--skip-generated',
      '--generated-root=gen',
      '--processor-output=out',
      '--test-only',
      '--sources',
      'A.java',
      '',
    ]);
  });

  it('writes the source and target levels when there is no release', () => {
    const lines = written({}, () => ({ compiler: { ...compiler, source: '11', target: '17' } }));

    expect(lines.slice(lines.indexOf('--project-arg=-parameters'), -4)).toEqual([
      '--project-arg=-parameters',
      '--source=11',
      '--target=17',
    ]);
    expect(lines.filter((line) => line.startsWith('--release'))).toEqual([]);
  });

  it('leaves out the levels, encoding and generated roots the set does not name', () => {
    const lines = written({}, () => ({}));

    expect(
      lines.filter((line) => /^(--source=|--target=|--release|-encoding|--skip)/u.test(line)),
    ).toEqual([]);
  });

  it('puts the libraries that are Java modules on the module path and the rest on the class path', () => {
    const lines = written(
      { 'lib-module/module-info.class': '', 'lib-plain/A.class': '', 'own/B.class': '' },
      (root) => ({
        modular: true,
        classpath: [
          path.join(root, 'lib-module'),
          path.join(root, 'lib-plain'),
          path.join(root, 'own'),
          path.join(root, 'absent'),
        ],
        compiled: [path.join(root, 'lib-plain')],
        own: [path.join(root, 'own')],
      }),
    );
    const at = lines.indexOf('--module-path');

    expect(lines[at + 1]).toMatch(/^.*lib-module$/u);
    expect(lines[lines.indexOf('-classpath') + 1]).toMatch(/^.*lib-plain.*own.*absent.*$/u);
  });

  it('puts every existing library on the module path when the set is lookup-all, none when it is not modular', () => {
    const files = { 'lib-plain/A.class': '' };
    const all = written(files, (root) => ({
      modular: 'all',
      classpath: [path.join(root, 'lib-plain')],
    }));
    const none = written(files, (root) => ({
      modular: false,
      classpath: [path.join(root, 'lib-plain')],
    }));

    expect(all.filter((line) => line === '--module-path')).toEqual(['--module-path']);
    expect(none.filter((line) => line === '--module-path')).toEqual([]);
  });
});

describe('the Error Prone compile of the sets the engine handed back', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  function finishing({ writesReport }: { readonly writesReport: boolean }) {
    const { context } = contextFor(
      { 'set.args': '--sources\n/src/A.java\n', 'home/.keep': '' },
      '',
    );
    vi.stubEnv('HOME', path.join(context.module.basedir, 'home'));
    const report = path.join(context.module.basedir, 'errorprone.json');
    const environments: (Readonly<Record<string, string | undefined>> | undefined)[] = [];
    const spawn: JavaSpawn = (_command, args, options) => {
      environments.push(options.env);
      if (args.includes('-XshowSettings:properties')) {
        return spawnResult({ status: 0, stderr: 'java.vendor = Fake\njava.version = 21\n' });
      }
      if (writesReport) {
        writeFileSync(report, 'ran');
      }
      return spawnResult({ status: 0 });
    };
    const argumentFiles = [path.join(context.module.basedir, 'set.args')];
    return {
      report,
      environments,
      finish: () => {
        finishErrorProne({ ...context, spawn }, { report, argumentFiles, java: '/jdk/bin/java' });
      },
    };
  }

  it('keeps the report the compile writes and fails a compile that writes none', () => {
    const written = finishing({ writesReport: true });
    written.finish();

    expect(readFileSync(written.report, 'utf8')).toBe('ran');
    expect(finishing({ writesReport: false }).finish).toThrow(
      'Error Prone failed with exit code 0',
    );
  });

  it("keeps the engine's log from the annotation processors of the project", () => {
    vi.stubEnv('NITPICKER_ENGINE_CRASHES', '/log');
    const { environments, finish } = finishing({ writesReport: true });
    finish();
    const passed = environments.at(-1);

    expect(passed?.['HOME']).toBe(process.env['HOME']);
    expect(passed).not.toHaveProperty('NITPICKER_ENGINE_CRASHES');
  });

  it('writes an empty report when the engine took every set', () => {
    const { context } = contextFor({}, '');
    const report = path.join(context.module.basedir, 'errorprone.json');

    finishErrorProne(context, { report, argumentFiles: [], java: '' });

    expect(readFileSync(report, 'utf8')).toBe('[]\n');
  });
});

describe('the processor path', () => {
  it('is empty when the POM declares an empty list of processor paths', () => {
    const compiler = { processorPaths: [], processorRepositories: [], proc: undefined };

    expect(processorPath(['/m2/lombok.jar'], compiler, {})).toEqual([]);
  });
});

describe('the generated sources of a project that analyzes them', () => {
  it('are not listed as folders to skip', () => {
    const { context } = contextFor(
      { 'src/main/java/demo/A.java': 'class A {}' },
      'openjdk version "21"',
    );
    const prepared = (configs: unknown) => {
      const [file = ''] = prepareErrorProne(
        { ...context, configs, environment: {} },
        false,
      ).argumentFiles;
      return readFileSync(file, 'utf8').includes('--generated-root=');
    };
    vi.stubEnv('JAVA_HOME', '/nitpicker-absent-jdk');

    expect(prepared({ generated: { analyze: true } })).toBe(false);
  });
});
