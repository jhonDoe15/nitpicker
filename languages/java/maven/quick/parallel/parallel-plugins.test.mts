import { describe, expect, it } from 'vitest';
import { parseXml } from '../../../../../shared/ingest/report-records.mts';
import { hasParallelPlugins } from './parallel-plugins.mts';

const withPlugins = (plugins: string) =>
  parseXml(`<project><build><plugins>${plugins}</plugins></build></project>`);
const plugin = (group: string, artifact: string, rest = '') =>
  `<plugin><groupId>${group}</groupId><artifactId>${artifact}</artifactId>${rest}</plugin>`;
const execution = (goal: string, phase = '') =>
  `<executions><execution>${phase}<goals><goal>${goal}</goal></goals></execution></executions>`;

describe('hasParallelPlugins', () => {
  it.each([
    ['no plugins', ''],
    [
      'the plugins of a plain build',
      '<plugin><artifactId>maven-compiler-plugin</artifactId></plugin>',
    ],
    [
      'Kotlin without kapt',
      plugin('org.jetbrains.kotlin', 'kotlin-maven-plugin', execution('compile')),
    ],
    [
      'an unknown plugin that runs after the tests',
      plugin('demo', 'image-plugin', execution('build', '<phase>package</phase>')),
    ],
    [
      'an unknown plugin that is switched off',
      plugin('demo', 'image-plugin', execution('build', '<phase>none</phase>')),
    ],
    [
      'a known plugin that extends the build',
      plugin(
        'org.springframework.boot',
        'spring-boot-maven-plugin',
        '<extensions>true</extensions>',
      ),
    ],
    ['an unknown plugin that runs nothing', plugin('demo', 'image-plugin')],
  ])('accepts %s', (_name, plugins) => {
    expect(hasParallelPlugins(withPlugins(plugins), 'jar')).toBe(true);
  });

  it.each([
    [
      'an unknown plugin that runs before the tests',
      plugin('demo', 'code-plugin', execution('write', '<phase>generate-sources</phase>')),
    ],
    ['an unknown plugin without a phase', plugin('demo', 'code-plugin', execution('write'))],
    [
      'an unknown plugin that extends the build',
      plugin('demo', 'code-plugin', '<extensions>true</extensions>'),
    ],
    [
      'Kotlin annotation processing',
      plugin('org.jetbrains.kotlin', 'kotlin-maven-plugin', execution('kapt')),
    ],
  ])('refuses %s', (_name, plugins) => {
    expect(hasParallelPlugins(withPlugins(plugins), 'jar')).toBe(false);
  });

  it.each(['war', 'pom'])('accepts the packaging %s', (packaging) => {
    expect(hasParallelPlugins(withPlugins(''), packaging)).toBe(true);
  });

  it('refuses a packaging whose plugins the POM does not name', () => {
    expect(hasParallelPlugins(withPlugins(''), 'bundle')).toBe(false);
  });
});
