import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  statSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readPinnedTools } from '../catalog/java-build.mts';
import {
  archunitTool,
  cacheDirectory,
  formatTool,
  publishDirectory,
  resolveTools,
  toolDependencies,
} from './maven-tools.mts';
import { toolPath, writeToolsProject } from './programs/tools-project.mts';

const roots: string[] = [];
const pinned = readPinnedTools();
const GOOGLE = {
  name: 'format',
  coordinates: [
    `com.google.googlejavaformat:google-java-format:${String(pinned['googleJavaFormat'])}`,
  ],
};
const PALANTIR = {
  name: 'format-palantir',
  coordinates: [
    `com.palantir.javaformat:palantir-java-format:${String(pinned['palantirJavaFormat'])}`,
  ],
};
const FAKE_MAVEN = [
  '#!/bin/sh',
  'previous=""',
  'for argument in "$@"; do',
  '  if [ "$previous" = "--file" ]; then pom="$argument"; fi',
  '  previous="$argument"',
  'done',
  'directory=$(dirname "$pom")',
  'for module in "$directory"/*/; do',
  '  printf "%s" "$pom" > "${module}classpath.txt"',
  'done',
  '',
].join('\n');

afterEach(() => {
  vi.unstubAllEnvs();
  for (const root of roots.splice(0)) {
    rmSync(root, { recursive: true, force: true });
  }
});

function resolvedWith(javaStyle: string, spring = false) {
  const root = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-tools-')));
  roots.push(root);
  const maven = path.join(root, 'fake-mvn');
  writeFileSync(maven, FAKE_MAVEN);
  chmodSync(maven, 0o755);
  return Object.keys(
    resolveTools({
      projectRoot: root,
      maven,
      environment: { XDG_CACHE_HOME: path.join(root, 'cache') },
      pinned,
      launcherVersions: [],
      extraTools: [
        ...formatTool(javaStyle, pinned),
        ...archunitTool(pinned, { runsRules: spring }),
      ],
    }),
  );
}

describe('formatTool', () => {
  it('asks for the google-java-format jar for the google and aosp styles, and by default', () => {
    expect(formatTool('google', pinned)).toEqual([GOOGLE]);
    expect(formatTool('aosp', pinned)).toEqual([GOOGLE]);
    expect(formatTool(undefined, pinned)).toEqual([GOOGLE]);
  });

  it('asks for the palantir-java-format jar only for the palantir style, and for none when no formatter runs', () => {
    expect(formatTool('palantir', pinned)).toEqual([PALANTIR]);
    expect(formatTool('none', pinned)).toEqual([]);
  });
});

describe('formatTool with a declared version', () => {
  it('asks for the version the build file pins, for either formatter', () => {
    expect(formatTool('palantir', pinned, '2.90.0')).toEqual([
      {
        name: 'format-palantir',
        coordinates: ['com.palantir.javaformat:palantir-java-format:2.90.0'],
      },
    ]);
    expect(formatTool('aosp', pinned, '1.17.0')).toEqual([
      { name: 'format', coordinates: ['com.google.googlejavaformat:google-java-format:1.17.0'] },
    ]);
  });
});

describe('archunitTool', () => {
  it('asks for the pinned ArchUnit jar only for a build with a module that runs the architecture rules', () => {
    expect([
      archunitTool(pinned, { runsRules: true }),
      archunitTool(pinned, { runsRules: false }),
    ]).toEqual([
      [
        {
          name: 'archunit',
          coordinates: [
            `com.tngtech.archunit:archunit:${String(pinned['archunit'])}`,
            `org.ow2.asm:asm-analysis:${String(pinned['asm'])}`,
          ],
        },
      ],
      [],
    ]);
  });
});

describe.skipIf(process.platform === 'win32')('cacheDirectory', () => {
  it('names a directory inside a private nitpicker directory under XDG_CACHE_HOME', () => {
    const home = realpathSync(mkdtempSync(path.join(tmpdir(), 'nitpicker-cache-root-')));
    roots.push(home);
    const directory = cacheDirectory('spring-arch', { XDG_CACHE_HOME: home });
    const root = path.join(home, 'nitpicker');

    expect([directory, statSync(root).mode & 0o077]).toEqual([path.join(root, 'spring-arch'), 0]);
  });
});

describe('toolDependencies', () => {
  it('carries no formatter of its own, so a style that does not need one resolves none', () => {
    expect(Object.keys(toolDependencies(pinned))).toEqual([
      'pmd',
      'forbiddenapis',
      'spotbugs',
      'spotbugsPlugins',
      'checkstyle',
      'errorprone',
      'jacoco',
      'pit',
      'pit-junit5',
      'pit-testng',
    ]);
    expect(Object.keys(toolDependencies(pinned, [], formatTool('palantir', pinned)))).toEqual([
      'pmd',
      'forbiddenapis',
      'spotbugs',
      'spotbugsPlugins',
      'checkstyle',
      'errorprone',
      'jacoco',
      'pit',
      'pit-junit5',
      'pit-testng',
      'format-palantir',
    ]);
  });
});

describe.skipIf(process.platform === 'win32')('resolveTools', () => {
  const common = [
    'pmd',
    'forbiddenapis',
    'spotbugs',
    'spotbugsPlugins',
    'checkstyle',
    'errorprone',
    'jacoco',
    'pit',
    'pit-junit5',
    'pit-testng',
  ];

  it('resolves the google jar for google, the palantir jar for palantir and no formatter for none', () => {
    expect(resolvedWith('google')).toEqual([...common, 'format']);
    expect(resolvedWith('palantir')).toEqual([...common, 'format-palantir']);
    expect(resolvedWith('none')).toEqual(common);
  });

  it('resolves ArchUnit with the other tools, under its own cache key, when a module uses Spring', () => {
    expect(resolvedWith('google', true)).toEqual([...common, 'format', 'archunit']);
  });
});

describe('publishing a staged cache folder', () => {
  function staged(name: string, text: string) {
    const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-publish-'));
    roots.push(root);
    const folder = path.join(root, name);
    mkdirSync(folder);
    writeFileSync(path.join(folder, 'marker'), text);
    return { root, folder };
  }

  it('moves the staging folder to the target', () => {
    const { root, folder } = staged('staging', 'new');
    const target = path.join(root, 'target');

    publishDirectory(folder, target);

    expect([existsSync(folder), readFileSync(path.join(target, 'marker'), 'utf8')]).toEqual([
      false,
      'new',
    ]);
  });

  it('keeps the target another run published first and drops its own staging folder', () => {
    const { root, folder } = staged('staging', 'late');
    const target = path.join(root, 'target');
    mkdirSync(target);
    writeFileSync(path.join(target, 'marker'), 'first');
    writeFileSync(path.join(target, 'other'), 'kept');

    publishDirectory(folder, target);

    expect([existsSync(folder), readFileSync(path.join(target, 'marker'), 'utf8')]).toEqual([
      false,
      'first',
    ]);
  });

  it('rethrows when the move fails and no target exists', () => {
    const { root } = staged('unused', '');

    expect(() => {
      publishDirectory(path.join(root, 'missing'), path.join(root, 'target'));
    }).toThrow(/ENOENT/u);
  });
});

describe('writeToolsProject', () => {
  it('lists the repositories a tool declares before its dependencies, and refuses a tool outside', () => {
    const directory = mkdtempSync(path.join(tmpdir(), 'nitpicker-tools-project-'));
    roots.push(directory);
    const repository = '<repository><id>own</id><url>https://repo.example.org</url></repository>';
    const dependency = '<dependency><groupId>g</groupId><artifactId>a</artifactId></dependency>';

    writeToolsProject(directory, { errorprone: [repository, dependency], pmd: [dependency] });

    const pom = (name: string, body: string) =>
      [
        '<project xmlns="http://maven.apache.org/POM/4.0.0">',
        '<modelVersion>4.0.0</modelVersion>',
        `<groupId>nitpicker.tools</groupId><artifactId>${name}</artifactId><version>1</version>`,
        '<packaging>pom</packaging>',
        body,
        '</project>',
        '',
      ].join('\n');
    expect(readFileSync(path.join(directory, 'errorprone/pom.xml'), 'utf8')).toBe(
      pom(
        'errorprone',
        `<repositories>${repository}</repositories><dependencies>${dependency}</dependencies>`,
      ),
    );
    expect(readFileSync(path.join(directory, 'pmd/pom.xml'), 'utf8')).toBe(
      pom('pmd', `<dependencies>${dependency}</dependencies>`),
    );
    expect(() => toolPath(directory, '..', 'elsewhere')).toThrow(/is outside/u);
  });
});
