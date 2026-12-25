import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { toolDependencies as untypedToolDependencies } from '../../maven-tools.mts';
import { detektArguments, detektClasspath, jdkHome } from './kotlin-detekt.mts';
import { type KotlinPinned, kotlinTools } from './kotlin-dependencies.mts';
import { ktfmtArguments, ktlintArguments } from './kotlin-format.mts';
import { psiArguments } from './kotlin-programs.mts';
import { textOf } from '../../../../../shared/values/readers.mts';
import type { KotlinRoots } from '../../typed/kotlin-types.mts';

const toolDependencies: (
  pinned: KotlinPinned,
  jvmTools: unknown[],
  extra: unknown[],
) => Readonly<Record<string, readonly string[]>> = untypedToolDependencies;

import { pinnedKotlinTools as readPinnedTools } from '../../test-support/pinned-kotlin-tools.mts';

const roots: string[] = [];
const kotlin: KotlinRoots = {
  jdkToolchain: undefined,
  allOpen: { annotations: [], presets: [] },
  sourceRoots: ['/work/app/src/main/java', '/work/app/src/main/kotlin'],
  testSourceRoots: ['/work/app/src/test/kotlin', '/work/app/src/main/kotlin'],
};
const module = { basedir: '/work/app', kotlin };

function tree(files: readonly string[]): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-arguments-'));
  roots.push(root);
  for (const name of files) {
    mkdirSync(path.dirname(path.join(root, name)), { recursive: true });
    writeFileSync(path.join(root, name), '');
  }
  return root;
}

afterEach(() => {
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

describe('detekt arguments', () => {
  it('layers the followed conventions, the project config, the one-way rules, the merged lists and the validation switch', () => {
    const detekt = path.resolve(import.meta.dirname, '../../../detekt');

    expect(
      detektArguments({
        module,
        report: '/work/app/target/nitpicker/detekt.sarif',
        options: {
          detektLayers: ['/tmp/conventions.yml', '/work/app/config/detekt.yml'],
          detektLists: '/tmp/lists.yml',
        },
        classpath: ['/lib/a.jar', '/lib/b.jar'],
        home: '/jdk',
      }),
    ).toEqual([
      ...['--input', '/work/app/src/main/java,/work/app/src/main/kotlin,/work/app/src/test/kotlin'],
      ...['--includes', '**/*.kt'],
      ...['--report', 'sarif:/work/app/target/nitpicker/detekt.sarif'],
      ...['--base-path', '/work/app'],
      '--build-upon-default-config',
      ...[
        '--config',
        [
          '/tmp/conventions.yml',
          '/work/app/config/detekt.yml',
          `${detekt}/nitpicker-detekt.yml`,
          '/tmp/lists.yml',
          `${detekt}/detekt-validation.yml`,
        ].join(','),
      ],
      ...['--classpath', '/lib/a.jar:/lib/b.jar'],
      ...['--jdk-home', '/jdk'],
    ]);
  });

  it('runs on the nitpicker config alone when the project has none', () => {
    const detekt = path.resolve(import.meta.dirname, '../../../detekt');

    expect(
      detektArguments({ module, report: 'r.sarif', options: {}, classpath: [], home: '/jdk' }),
    ).toEqual([
      ...['--input', '/work/app/src/main/java,/work/app/src/main/kotlin,/work/app/src/test/kotlin'],
      ...['--includes', '**/*.kt'],
      ...['--report', 'sarif:r.sarif'],
      ...['--base-path', '/work/app'],
      '--build-upon-default-config',
      ...['--config', `${detekt}/nitpicker-detekt.yml,${detekt}/detekt-validation.yml`],
      ...['--classpath', ''],
      ...['--jdk-home', '/jdk'],
    ]);
  });

  it('resolves types against detekt’s own standard library, the Java classes and the other libraries of both source sets', () => {
    const root = tree([
      'java-classes/.keep',
      'java-test-classes/.keep',
      'lib/guava.jar',
      'lib/junit.jar',
      'lib/kotlin-stdlib-1.9.jar',
      'classes/.keep',
    ]);
    const library = (name: string): string => path.join(root, 'lib', name);

    expect(
      detektClasspath({
        detektStdlib: ['/tools/kotlin-stdlib-2.0.21.jar'],
        javaClassDirectories: [
          path.join(root, 'java-classes'),
          path.join(root, 'java-test-classes'),
          path.join(root, 'missing-classes'),
        ],
        libraries: [
          library('kotlin-stdlib-1.9.jar'),
          library('guava.jar'),
          library('missing.jar'),
          path.join(root, 'classes'),
          library('guava.jar'),
          library('junit.jar'),
        ],
        ownOutputs: [path.join(root, 'classes')],
      }),
    ).toEqual([
      '/tools/kotlin-stdlib-2.0.21.jar',
      path.join(root, 'java-classes'),
      path.join(root, 'java-test-classes'),
      library('guava.jar'),
      library('junit.jar'),
    ]);
  });
});

describe('formatter and metrics arguments', () => {
  it('hands ktlint one glob per Kotlin root, relative to the module', () => {
    expect(ktlintArguments({ module, report: '/r/ktlint.sarif' })).toEqual([
      '--relative',
      '--reporter=sarif,output=/r/ktlint.sarif',
      'src/main/java/**/*.kt',
      'src/main/kotlin/**/*.kt',
      'src/test/kotlin/**/*.kt',
    ]);
  });

  it('hands ktlint a relative glob for a Kotlin root that is the module folder', () => {
    const { basedir, kotlin } = module;
    const flat = { basedir, kotlin: { ...kotlin, sourceRoots: [basedir], testSourceRoots: [] } };

    expect(ktlintArguments({ module: flat, report: 'r.sarif' }).at(-1)).toBe('**/*.kt');
  });

  it('hands ktlint the defaults file of the followed conventions before the globs', () => {
    expect(
      ktlintArguments({ module, report: 'r.sarif', defaultsFile: '/tmp/defaults.editorconfig' }),
    ).toEqual([
      '--relative',
      '--reporter=sarif,output=r.sarif',
      '--editorconfig=/tmp/defaults.editorconfig',
      'src/main/java/**/*.kt',
      'src/main/kotlin/**/*.kt',
      'src/test/kotlin/**/*.kt',
    ]);
  });

  it('hands ktfmt its style, the editorconfig switch and the files relative to the module', () => {
    const files = ['/work/app/src/main/kotlin/A.kt'];

    expect(
      ktfmtArguments({ module, options: { ktfmtStyle: 'google', ktfmtEditorconfig: true }, files }),
    ).toEqual(['--google-style', '--dry-run', '--enable-editorconfig', 'src/main/kotlin/A.kt']);
    expect(
      ktfmtArguments({ module, options: { ktfmtStyle: 'meta', ktfmtEditorconfig: false }, files }),
    ).toEqual(['--meta-style', '--dry-run', 'src/main/kotlin/A.kt']);
    expect(
      ktfmtArguments({
        module,
        options: { ktfmtStyle: 'meta', ktfmtMaxWidth: 120, ktfmtEditorconfig: false },
        files,
      }),
    ).toEqual(['--meta-style', '--dry-run', '--max-width=120', 'src/main/kotlin/A.kt']);
  });

  it('runs the PSI program on the module, with the main roots then the test roots marked test:', () => {
    expect(
      psiArguments({
        metrics: '/r/kotlin-metrics.json',
        facts: '/r/kotlin-facts.json',
        module: {
          ...module,
          kotlin: {
            ...module.kotlin,
            testSourceRoots: ['/work/app/src/test/kotlin', '/work/app/src/test/java'],
          },
        },
      }),
    ).toEqual([
      '/r/kotlin-metrics.json',
      '/r/kotlin-facts.json',
      '/work/app',
      'src/main/java',
      'src/main/kotlin',
      'test:src/test/kotlin',
      'test:src/test/java',
    ]);
  });
});

describe('Kotlin tools', () => {
  const pinned = readPinnedTools();
  const everything =
    '<exclusions><exclusion><groupId>*</groupId><artifactId>*</artifactId></exclusion></exclusions>';
  const dependency = (coordinates: string, extra = ''): string => {
    const [groupId, artifactId, version, classifier] = coordinates.split(':');
    const id = `<groupId>${textOf(groupId)}</groupId><artifactId>${textOf(artifactId)}</artifactId><version>${textOf(version)}</version>`;
    return `<dependency>${id}${classifier === undefined ? '' : `<classifier>${classifier}</classifier>`}${extra}</dependency>`;
  };

  it('resolves the compiler with its dependencies and the fat jars without any', () => {
    const tools = toolDependencies(pinned, [], kotlinTools(pinned, 'ktlint'));

    expect(Object.keys(tools).filter((name) => /kotlin|detekt|kt/u.test(name))).toEqual([
      'kotlin-compiler',
      'detekt',
      'detekt-stdlib',
      'ktlint',
    ]);
    expect(tools['kotlin-compiler']).toEqual([
      dependency(`org.jetbrains.kotlin:kotlin-compiler-embeddable:${pinned.kotlinCompiler}`),
    ]);
    expect(tools['detekt']).toEqual([
      dependency(`io.gitlab.arturbosch.detekt:detekt-cli:${pinned.detekt}:all`, everything),
    ]);
    expect(tools['detekt-stdlib']).toEqual([
      dependency(`org.jetbrains.kotlin:kotlin-stdlib:${pinned.detektKotlin}`, everything),
    ]);
    expect(tools['ktlint']).toEqual([
      dependency(`com.pinterest.ktlint:ktlint-cli:${pinned.ktlint}:all`, everything),
    ]);
  });

  it('resolves ktfmt only for a project that formats with it, and no formatter otherwise', () => {
    expect(kotlinTools(pinned, 'ktfmt').map(({ name }) => name)).toEqual([
      'kotlin-compiler',
      'detekt',
      'detekt-stdlib',
      'ktfmt',
    ]);
    expect(kotlinTools(pinned, 'ktfmt').at(-1)?.coordinates).toEqual([
      `com.facebook:ktfmt:${pinned.ktfmt}:with-dependencies`,
    ]);
    expect(kotlinTools(pinned, 'none').map(({ name }) => name)).toEqual([
      'kotlin-compiler',
      'detekt',
      'detekt-stdlib',
    ]);
  });
});

describe('the JDK detekt resolves types against', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
  });

  function toolchainHome(): string {
    const home = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-jdk-'));
    roots.push(home);
    mkdirSync(path.join(home, '.m2'));
    writeFileSync(
      path.join(home, '.m2', 'toolchains.xml'),
      '<toolchains><toolchain><type>jdk</type><provides><version>17</version></provides><configuration><jdkHome>/jdks/17</jdkHome></configuration></toolchain></toolchains>',
    );
    return home;
  }

  function runningJdk(): string {
    const home = mkdtempSync(path.join(tmpdir(), 'nitpicker-kotlin-running-jdk-'));
    roots.push(home);
    mkdirSync(path.join(home, 'bin'));
    writeFileSync(
      path.join(home, 'bin', 'java'),
      '#!/bin/sh\necho "    java.home = /running/jdk" >&2\n',
      { mode: 0o755 },
    );
    return home;
  }

  it('is the toolchain the build selects', () => {
    const context = { projectRoot: '/p', environment: {}, home: toolchainHome() };

    expect(jdkHome({ jdkToolchain: { version: '17' } }, context)).toEqual({ home: '/jdks/17' });
  });

  it('is the JDK the build runs on when no toolchain is selected', () => {
    vi.stubEnv('JAVA_HOME', runningJdk());

    expect(jdkHome({})).toEqual({ home: '/running/jdk' });
  });

  it('is the JDK the build runs on, with a note, when no toolchains file lists the selected one', () => {
    vi.stubEnv('JAVA_HOME', runningJdk());
    const context = { projectRoot: '/p', environment: {}, home: toolchainHome(), maven: '/none' };

    expect(jdkHome({ jdkToolchain: { version: '21' } }, context)).toEqual({
      home: '/running/jdk',
      note: 'The build selects the JDK toolchain {"version":"21"}, which no toolchains file lists, so detekt resolves JDK types against /running/jdk',
    });
  });
});
