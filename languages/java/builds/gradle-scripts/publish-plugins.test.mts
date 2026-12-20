import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';

const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../../gradle');
const SCRIPTS = ['nitpicker.init.gradle', 'kotlin/kotlin-source-modules.gradle'];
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

describe('Gradle published-library detection', () => {
  it.each(SCRIPTS)(
    'counts a module with a publish plugin as published, even before it declares a publication (%s)',
    (script) => {
      const text = readFileSync(path.join(GRADLE_DIRECTORY, script), 'utf8');
      const list = /def publishPlugins = \[([^\]]*)\]/u.exec(text)?.[1] ?? '';
      expect([...list.matchAll(/'([^']+)'/gu)].map(([, name]) => name)).toEqual(
        expect.arrayContaining(PUBLISH_PLUGINS),
      );
      expect(text).toContain('publishPlugins.any { project.pluginManager.hasPlugin(it) }');
      expect(text).toContain(
        "project.extensions.findByName('publishing')?.publications?.isEmpty() == false",
      );
    },
  );
});
