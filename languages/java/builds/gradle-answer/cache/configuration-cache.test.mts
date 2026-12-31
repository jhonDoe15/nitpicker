import { readFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useTempProjects } from '../../../../../shared/test-support/temp-projects.mts';
import {
  cacheFlags,
  refusedByCache,
  stableFile,
  usesConfigurationCache,
} from './configuration-cache.mts';

const projectWith = useTempProjects('nitpicker-configuration-cache-');
const ON = 'org.gradle.configuration-cache=true\n';

function used(files: Readonly<Record<string, string>>): boolean {
  const root = projectWith({ 'settings.gradle': '', ...files });
  return usesConfigurationCache(root, { GRADLE_USER_HOME: path.join(root, 'home') });
}

describe("Gradle's configuration cache", () => {
  it('is used only where the project turns it on', () => {
    expect(used({ 'gradle.properties': ON })).toBe(true);
    expect(used({ 'gradle.properties': 'org.gradle.unsafe.configuration-cache = true\n' })).toBe(
      true,
    );
    expect(used({})).toBe(false);
    expect(used({ 'gradle.properties': '# org.gradle.configuration-cache=true\n' })).toBe(false);
  });

  it('lets the user home overrule the project, as Gradle does', () => {
    const off = 'org.gradle.configuration-cache=false\n';
    expect(used({ 'gradle.properties': ON, 'home/gradle.properties': off })).toBe(false);
    expect(used({ 'gradle.properties': off, 'home/gradle.properties': ON })).toBe(true);
  });

  it('is left out where the project lets problems of the cache pass', () => {
    expect(
      used({ 'gradle.properties': `${ON}org.gradle.configuration-cache.problems=warn\n` }),
    ).toBe(false);
  });

  it('is turned on or off by name', () => {
    expect(cacheFlags(true)).toEqual(['--configuration-cache']);
    expect(cacheFlags(false)).toEqual(['--no-configuration-cache']);
  });

  it('tells its own refusal from another failure', () => {
    const report = 'See the complete report at file://build/reports/configuration-cache/x.html';
    expect(refusedByCache(new Error(report))).toBe(true);
    expect(refusedByCache(new Error('Compilation failed'))).toBe(false);
  });

  it('keeps one file for one content', () => {
    const file = stableFile('{"a":1}');
    expect(stableFile('{"a":1}')).toBe(file);
    expect(stableFile('{"a":2}')).not.toBe(file);
    expect(readFileSync(file, 'utf8')).toBe('{"a":1}');
  });
});
