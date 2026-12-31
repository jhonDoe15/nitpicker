import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../test-support/temporary-trees.mts';
import { parseAnalyzerReport } from '../../../core/diff/comparison/finding-schema.mts';
import type { Entry } from './typed/dependency-report.mts';
import { dependencyFindings, readDependencyFindings } from './dependencies.mts';
import {
  classWithStrings,
  descriptorOfLength,
} from '../builds/classes/test-support/class-bytes.mts';

const trees = temporaryTrees('nitpicker-dependencies-');
afterEach(trees.cleanup);

function declared(group: string, name: string, extra: Partial<Entry> = {}): Entry {
  return {
    configuration: 'implementation',
    group,
    name,
    archives: [`${name}.jar`],
    used: false,
    ...extra,
  };
}

const UNUSED_LANG = {
  tool: 'dependencies',
  rule: 'unused-declared-dependency',
  path: 'app/build.gradle.kts',
  identity: 'unused:org.apache.commons:commons-lang3',
  classification: 'enforceable',
  message:
    'Dependency org.apache.commons:commons-lang3 is declared in implementation but no main class uses it. ' +
    'Remove it, declare it testImplementation if only the tests use it, ' +
    'runtimeOnly if it is only needed at run time, ' +
    'or compileOnly if only its source annotations are needed.',
};

describe('dependencyFindings', () => {
  it('reports a main dependency no class reaches, and leaves the others alone', () => {
    const findings = dependencyFindings({
      buildFile: 'app/build.gradle.kts',
      analyzed: true,
      declared: [
        declared('org.apache.commons', 'commons-lang3'),
        declared('com.google.guava', 'guava', { used: true }),
        declared('org.springframework.boot', 'spring-boot-starter-actuator'),
        declared('org.junit', 'junit-bom', { archives: [] }),
      ],
    });

    expect(findings).toEqual([UNUSED_LANG]);
    expect(() => parseAnalyzerReport({ findings }, 'java')).not.toThrow();
  });

  it('reports a dependency declared in two configurations once', () => {
    const findings = dependencyFindings({
      analyzed: true,
      declared: [declared('g', 'a'), declared('g', 'a', { configuration: 'api' })],
    });

    expect(findings.map((finding) => [finding.identity, finding.path])).toEqual([
      ['unused:g:a', 'build.gradle'],
    ]);
  });

  it('names the Maven scopes on a Maven build', () => {
    const findings = dependencyFindings({
      build: 'maven',
      analyzed: true,
      declared: [declared('g', 'a', { configuration: 'compile' })],
    });

    expect(findings.map(({ path: file, message }) => [file, message])).toEqual([
      [
        'pom.xml',
        'Dependency g:a has compile scope but no main class uses it. ' +
          'Remove it, give it test scope if only the tests use it, runtime scope if it is only needed at run time, ' +
          'or provided scope if only its source annotations are needed.',
      ],
    ]);
  });

  it('leaves the Quarkus extensions a Quarkus extension module wires in by its build, not by imports', () => {
    const quarkus = [
      declared('io.quarkus', 'quarkus-hibernate-orm-deployment'),
      declared('io.quarkus', 'quarkus-rest'),
      declared('commons-io', 'commons-io'),
    ];
    const ids = (quarkusExtension: boolean) =>
      dependencyFindings({
        analyzed: true,
        declared: quarkus,
        ...(quarkusExtension ? { quarkusExtension: true as const } : {}),
      }).map(({ identity }) => identity);

    expect(ids(true)).toEqual(['unused:commons-io:commons-io']);
    expect(ids(false)).toEqual([
      'unused:io.quarkus:quarkus-hibernate-orm-deployment',
      'unused:io.quarkus:quarkus-rest',
      'unused:commons-io:commons-io',
    ]);
  });

  it('says nothing when the project has no main classes to compare with', () => {
    expect(dependencyFindings({ analyzed: false, declared: [declared('g', 'a')] })).toEqual([]);
  });

  it('says nothing about a report that declares nothing or lists no archives', () => {
    const { archives: _archives, ...withoutArchives } = declared('g', 'a');

    expect(dependencyFindings({ analyzed: true })).toEqual([]);
    expect(dependencyFindings({ analyzed: true, declared: [withoutArchives] })).toEqual([]);
  });
});

describe('readDependencyFindings', () => {
  it('reads dependencies.json and tolerates its absence', () => {
    const root = trees.tree();
    expect(readDependencyFindings(root)).toEqual([]);
    writeFileSync(
      path.join(root, 'dependencies.json'),
      JSON.stringify({
        buildFile: 'app/build.gradle.kts',
        analyzed: true,
        declared: [declared('org.apache.commons', 'commons-lang3')],
      }),
    );

    expect(readDependencyFindings(root)).toEqual([UNUSED_LANG]);
  });

  it('decides usage from the class directories and archives the Gradle task lists', () => {
    const root = trees.tree();
    const field = descriptorOfLength(69, 'org/acme/widgets');
    const write = (file: string, bytes: string | Uint8Array): void => {
      mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
      writeFileSync(path.join(root, file), bytes);
    };
    write('classes/demo/A.class', classWithStrings([field]));
    write(`widgets/${field.slice(1, -1)}.class`, '');
    write('lang/org/apache/commons/lang3/StringUtils.class', '');
    const entry = (group: string, name: string): Entry =>
      declared(group, name, { archivePaths: [path.join(root, name)] });
    write(
      'dependencies.json',
      JSON.stringify({
        buildFile: 'app/build.gradle.kts',
        analyzed: true,
        classDirectories: [path.join(root, 'classes')],
        declared: [
          {
            ...entry('org.apache.commons', 'commons-lang3'),
            archivePaths: [path.join(root, 'lang')],
          },
          { ...entry('org.acme', 'widgets'), archivePaths: [path.join(root, 'widgets')] },
        ],
      }),
    );

    expect(readDependencyFindings(root)).toEqual([UNUSED_LANG]);
  });

  it('takes the usage it is given, and reads the classes itself when the count does not fit', () => {
    const root = trees.tree();
    const report = path.join(root, 'dependencies.json');
    const lang = declared('org.apache.commons', 'commons-lang3', { archivePaths: [] });
    writeFileSync(
      report,
      JSON.stringify({
        buildFile: 'app/build.gradle.kts',
        analyzed: true,
        classDirectories: [root],
        declared: [lang],
      }),
    );

    expect(readDependencyFindings(root, new Map([[report, [true]]]))).toEqual([]);
    expect(readDependencyFindings(root, new Map([[report, [true, true]]]))).toEqual([UNUSED_LANG]);
  });

  it('reads a Quarkus extension module from the extension file its build writes', () => {
    const root = trees.tree();
    mkdirSync(path.join(root, 'classes/META-INF'), { recursive: true });
    writeFileSync(path.join(root, 'classes/META-INF/quarkus-extension.yaml'), 'name: x\n');
    writeFileSync(
      path.join(root, 'dependencies.json'),
      JSON.stringify({
        analyzed: true,
        classDirectories: [path.join(root, 'classes')],
        declared: [declared('io.quarkus', 'quarkus-arc'), declared('commons-io', 'commons-io')],
      }),
    );

    expect(readDependencyFindings(root).map(({ identity }) => identity)).toEqual([
      'unused:commons-io:commons-io',
    ]);
  });
});

describe('a dependency report without entries', () => {
  it.each([
    ['declares nothing', {}],
    [
      'lists a dependency with no archives',
      { declared: [{ configuration: 'implementation', group: 'a', name: 'b' }] },
    ],
  ])('finds nothing when the build %s', (_case, extra) => {
    const root = trees.tree();
    const report = { analyzed: true, classDirectories: [root], ...extra };
    writeFileSync(path.join(root, 'dependencies.json'), JSON.stringify(report));

    expect(readDependencyFindings(root)).toEqual([]);
  });
});
