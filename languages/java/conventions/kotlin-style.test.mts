import { afterEach, describe, expect, it } from 'vitest';
import { kotlinProjects } from '../adapters/kotlin/test-support/kotlin-project.mts';
import { textConventions } from '../adapters/kotlin/style/kotlin-style-files.mts';
import { kotlinStyle } from './kotlin-style.mts';
import { linkSentence } from '../../../shared/messages/test-support/link-sentence.mts';

const projects = kotlinProjects();

afterEach(projects.remove);

describe('the Kotlin style summary', () => {
  it('names the problem when the settings cannot be read', () => {
    const projectRoot = projects.project({ 'build.gradle.kts': '' });
    const config = {
      kotlin: { formatter: 'ktlint', detektConfig: 'config/detekt.yml' },
      tools: { detekt: { precedence: ['nitpicker'] } },
    };

    expect(kotlinStyle({ config, projectRoot }).summary({})).toEqual([
      `Could not read the Kotlin style settings: "kotlin.detektConfig" is config/detekt.yml, which does not exist: create it, or change or remove "kotlin.detektConfig". ${linkSentence('projectToolConfigMissing')}`,
    ]);
  });
});

describe('the conventions as text', () => {
  it('keeps a convention without a choice, and writes a number as text', () => {
    expect(textConventions({ 'kotlin.indentation': undefined, 'kotlin.lineLength': 120 })).toEqual({
      'kotlin.indentation': undefined,
      'kotlin.lineLength': '120',
    });
  });
});

describe('the Kotlin style of a Maven build', () => {
  const headPolicy = { kotlin: { formatter: 'ktfmt', build: 'maven', ktfmtStyle: 'google' } };
  const config = { tools: { ktfmt: { precedence: ['project', 'nitpicker'] } } };

  it('follows the facts of the head policy for the base and the head alike', () => {
    const projectRoot = projects.project({ 'pom.xml': '<project/>' });
    const source = { readMany: () => new Map(), paths: () => [] };
    const style = kotlinStyle({ config, projectRoot, source, headPolicy });

    expect(style.unused).toEqual({ 'kotlin.trailingCommas': 'ktfmt always adds trailing commas' });
    expect(style.project).toEqual({
      'kotlin.indentation': { choice: '2', from: 'your build file' },
    });
  });

  it('reads the formatter of the head policy, not the one named in the base files', () => {
    const projectRoot = projects.project({ 'pom.xml': '<project/>' });
    const source = {
      readMany: () =>
        new Map([['build.gradle.kts', 'plugins { id("org.jlleitschuh.gradle.ktlint") }']]),
      paths: () => [],
    };
    const none = { kotlin: { formatter: 'none', build: 'maven' } };

    expect(
      Object.keys(kotlinStyle({ config, projectRoot, source, headPolicy: none }).unused),
    ).toEqual(['kotlin.trailingCommas', 'kotlin.indentation', 'kotlin.lineLength']);
  });
});

describe('the Kotlin style of a Gradle build', () => {
  it('reads the formatter from the given files, not from the ones on disk', () => {
    const projectRoot = projects.project({ 'build.gradle.kts': '' });
    const build = 'plugins { id("com.ncorti.ktfmt.gradle") }\nktfmt { googleStyle() }\n';
    const source = {
      readMany: () => new Map([['build.gradle.kts', build]]),
      paths: () => [],
    };
    const config = { tools: { ktfmt: { precedence: ['project', 'nitpicker'] } } };

    expect(kotlinStyle({ config, projectRoot }).project).toEqual({});
    expect(kotlinStyle({ config, projectRoot, source }).project).toEqual({
      'kotlin.indentation': { choice: '2', from: 'your build file' },
    });
  });

  it('takes nothing from detekt when the project has no detekt config', () => {
    const projectRoot = projects.project({ 'build.gradle.kts': '' });
    const config = { tools: { detekt: { precedence: ['project', 'nitpicker'] } } };

    expect(kotlinStyle({ config, projectRoot }).project).toEqual({});
  });

  it.each([
    ['active: true', 'explicit'],
    ['active: false', 'wildcard'],
  ])('reads %s of the WildcardImport rule in the detekt config', (setting, choice) => {
    const projectRoot = projects.project({
      'build.gradle.kts': '',
      'detekt.yml': `style:\n  WildcardImport:\n    ${setting}\n`,
    });
    const config = {
      kotlin: { detektConfig: 'detekt.yml' },
      tools: { detekt: { precedence: ['project', 'nitpicker'] } },
    };

    expect(kotlinStyle({ config, projectRoot }).project).toEqual({
      'kotlin.wildcardImports': { choice, from: 'your detekt config' },
    });
  });
});
