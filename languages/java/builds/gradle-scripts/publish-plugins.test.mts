import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const SCRIPTS = [
  'nitpicker.init.gradle',
  'kotlin/kotlin-source-modules.gradle',
  'answer/project-answer.gradle',
];
const PUBLISH_PLUGINS = [
  'maven-publish',
  'ivy-publish',
  'com.vanniktech.maven.publish',
  'com.vanniktech.maven.publish.base',
  'com.gradleup.nmcp',
  'io.github.gradle-nexus.publish-plugin',
  'com.gradle.plugin-publish',
  'java-gradle-plugin',
];

function linesWith(text: string, fragment: string): string[] {
  return text
    .split('\n')
    .filter((line) => line.includes(fragment))
    .map((line) => line.trim());
}

describe('Gradle published-library detection', () => {
  it.each(SCRIPTS)(
    'counts a module with a publish plugin as published, even before it declares a publication (%s)',
    (script) => {
      const text = readFileSync(path.join(GRADLE_DIRECTORY, script), 'utf8');
      const list = /def publishPlugins = \[([^\]]*)\]/u.exec(text)?.[1] ?? '';
      expect([...list.matchAll(/'([^']+)'/gu)].map(([, name]) => name)).toEqual(PUBLISH_PLUGINS);
      expect(linesWith(text, 'publishPlugins.any')).toEqual([
        'publishPlugins.any { project.pluginManager.hasPlugin(it) }',
      ]);
      expect(linesWith(text, "findByName('publishing')")).toEqual([
        "project.extensions.findByName('publishing')?.publications?.isEmpty() == false ||",
      ]);
    },
  );
});
