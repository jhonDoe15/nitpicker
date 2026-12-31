import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
import { mavenModule } from '../../test-support/maven-module.mts';
import { hasHiddenLinks, moduleLinks } from './module-links.mts';

const NOTHING = { artifacts: [], paths: [] };
const COMPILER = 'org.apache.maven.plugins:maven-compiler-plugin';
const HELPER = 'org.codehaus.mojo:build-helper-maven-plugin';

function linksOf(build: string, requires: readonly string[] = []) {
  const project = parseXml(`<project><build>${build}</build></project>`);
  return moduleLinks(project, { basedir: '/shop/app', requires });
}

function plugin(name: string, body: string): string {
  const [group, artifact] = name.split(':');
  return `<plugins><plugin><groupId>${String(group)}</groupId><artifactId>${String(artifact)}</artifactId>${body}</plugin></plugins>`;
}

const configuration = (body: string) => `<configuration>${body}</configuration>`;
const execution = (phase: string, body: string) =>
  `<executions><execution><phase>${phase}</phase>${configuration(body)}</execution></executions>`;

describe('moduleLinks', () => {
  it.each([
    ['a source folder', '<sourceDirectory>/shop/shared/src</sourceDirectory>', '/shop/shared/src'],
    [
      'a resource folder',
      '<resources><resource><directory>../shared</directory></resource></resources>',
      '/shop/shared',
    ],
    [
      'an execution before the tests',
      plugin(HELPER, execution('generate-sources', '<source>/shop/app/../shared</source>')),
      '/shop/shared',
    ],
    [
      'the settings of a plugin without executions',
      plugin(COMPILER, configuration('<dir>/shop/shared</dir>')),
      '/shop/shared',
    ],
    [
      'a folder Maven works out only during the build',
      plugin(HELPER, configuration('<dir>${maven.multiModuleProjectDirectory}/shared</dir>')),
      '${maven.multiModuleProjectDirectory}/shared',
    ],
  ])('names the outside path of %s', (_name, build, expected) => {
    expect(linksOf(build)).toEqual({ artifacts: [], paths: [expected] });
  });

  it.each([
    '-sourcepath /shop/app/src:/shop/app/../shared',
    '--source-path=../shared',
    '-Aschemas=src,src/../../shared',
    'file:///shop/shared',
    '../shared/**',
  ])('finds the outside folder inside the setting %s', (setting) => {
    const [found, ...others] = linksOf(
      plugin(COMPILER, configuration(`<arg>${setting}</arg>`)),
    ).paths;

    expect(found).toMatch(/^\/shop\/shared/u);
    expect(others).toEqual([]);
  });

  it('finds an unresolved folder inside a setting', () => {
    const setting = '<arg>--source-path=${maven.multiModuleProjectDirectory}/shared</arg>';

    expect(linksOf(plugin(COMPILER, configuration(setting))).paths).toEqual([
      '${maven.multiModuleProjectDirectory}/shared',
    ]);
  });

  it.each([
    ['a web address', plugin(HELPER, configuration('<url>https://example.com/api</url>'))],
    ['a compiler option', plugin(COMPILER, configuration('<arg>-Xlint:all,-serial</arg>'))],
    ['folders inside the module', '<directory>/shop/app/target</directory>'],
    ['the module folder', plugin(HELPER, configuration('<dir>/shop/app</dir>'))],
    ['a pattern', plugin(HELPER, configuration('<exclude>/static/**</exclude>'))],
    ['the git folder', plugin(HELPER, configuration('<dir>/shop/app/../.git</dir>'))],
    [
      'an execution after the tests',
      plugin(HELPER, execution('package', '<dir>/shop/shared</dir>')),
    ],
    [
      'a plugin the build skips',
      plugin('org.apache.maven.plugins:maven-surefire-plugin', configuration('<dir>/shop</dir>')),
    ],
  ])('ignores %s', (_name, build) => {
    expect(linksOf(build)).toEqual(NOTHING);
  });

  it('finds nothing in a module without build settings', () => {
    const project = parseXml('<project><artifactId>app</artifactId></project>');

    expect(moduleLinks(project, { basedir: '/shop/app', requires: [] })).toEqual(NOTHING);
  });

  it('names an artifact a plugin takes that is no dependency of the module', () => {
    const build = plugin(
      COMPILER,
      configuration(
        '<annotationProcessorPaths><path><groupId>shop</groupId><artifactId>processor</artifactId></path></annotationProcessorPaths>',
      ),
    );

    expect(linksOf(build)).toEqual({ artifacts: ['shop:processor'], paths: [] });
    expect(linksOf(build, ['shop:processor'])).toEqual(NOTHING);
  });
});

describe('hasHiddenLinks', () => {
  let root = '';

  beforeAll(() => {
    root = mkdtempSync(path.join(tmpdir(), 'nitpicker-maven-links-'));
    mkdirSync(path.join(root, 'api/target'), { recursive: true });
    writeFileSync(path.join(root, 'api.yaml'), '');
    writeFileSync(path.join(root, 'api/target/made.yaml'), '');
    writeFileSync(path.join(root, 'api/src.yaml'), '');
  });

  afterAll(() => {
    rmSync(root, { recursive: true, force: true });
  });

  function linked(links: Partial<typeof NOTHING | { artifacts: string[]; paths: string[] }>) {
    return hasHiddenLinks([
      mavenModule({ basedir: path.join(root, 'api'), coordinates: 'shop:api' }),
      mavenModule({ coordinates: 'shop:app', links: { ...NOTHING, ...links } }),
    ]);
  }

  it('accepts modules that name only outside artifacts', () => {
    expect(linked({ artifacts: ['org.mapstruct:mapstruct-processor'] })).toBe(false);
  });

  it('refuses an artifact another module builds', () => {
    expect(linked({ artifacts: ['shop:api'] })).toBe(true);
  });

  it.each([
    { file: 'api.yaml', hidden: false },
    { file: 'api/target/made.yaml', hidden: true },
    { file: 'missing.yaml', hidden: true },
    { file: 'api', hidden: true },
    { file: 'api/src.yaml', hidden: true },
  ])('answers $hidden for the outside path $file', ({ file, hidden }) => {
    expect(linked({ paths: [path.join(root, file)] })).toBe(hidden);
  });

  it.each([
    { packaging: 'jar', hidden: true },
    { packaging: 'pom', hidden: false },
  ])(
    'answers $hidden for a $packaging module that holds another module',
    ({ packaging, hidden }) => {
      const outer = mavenModule({ basedir: '/shop', packaging });
      const inner = mavenModule({ basedir: '/shop/gen', coordinates: 'shop:gen' });

      expect(hasHiddenLinks([outer, inner])).toBe(hidden);
    },
  );
});
