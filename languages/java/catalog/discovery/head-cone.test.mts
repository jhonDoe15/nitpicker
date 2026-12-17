import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { gradleHeadCone } from './head-cone.mts';

const { createGitRepository } = useGitFixtures();

const CONTAINED_SETTINGS = [
  "pluginManagement { includeBuild('build-logic') }",
  "include 'api', 'worker'",
  'includeBuild(file("tools/codegen"))',
].join('\n');
const CONTAINED_BUILD = [
  "apply from: rootProject.file('gradle/quality.gradle')",
  'apply(from = "gradle/publish.gradle.kts")',
  'val shards = (0..3).map { "shard$it" }',
  'into("$rootDir/build/dist")',
].join('\n');

function coneOf(files: Readonly<Record<string, string>>, folder = 'apps/ledger'): unknown {
  const repository = createGitRepository(files);
  return gradleHeadCone(repository.root, folder);
}

function noteFor(script: string): string {
  return `the head checkout of apps/ledger is a full checkout because apps/ledger/${script} reads a path outside apps/ledger`;
}

describe('gradleHeadCone', () => {
  it('gives a Gradle build that stays in its folder a cone of that folder', () => {
    expect(
      coneOf({
        'apps/ledger/settings.gradle': CONTAINED_SETTINGS,
        'apps/ledger/build.gradle.kts': CONTAINED_BUILD,
        'apps/ledger/api/build.gradle': "dependencies { implementation project(':worker') }\n",
        'apps/other/build.gradle': "apply from: '../../outside.gradle'\n",
      }),
    ).toEqual({ cone: 'apps/ledger' });
  });

  it('keeps the full checkout without a note for the repository root, a Maven build or a build without settings', () => {
    expect(coneOf({ 'settings.gradle': '' }, '.')).toEqual({});
    expect(coneOf({ 'apps/ledger/pom.xml': '<project/>\n' })).toEqual({});
    expect(coneOf({ 'apps/ledger/build.gradle': '' })).toEqual({});
    expect(coneOf({ 'apps/ledger books/settings.gradle': '' }, 'apps/ledger books')).toEqual({});
  });

  it.each([
    ['a parent folder in a path', "apply from: '../../gradle/common.gradle'"],
    ['a root project file outside the build', 'from(rootProject.file("../catalog.toml"))'],
    ['a sibling build', "includeFlat 'shared'"],
    ['an included build the scan cannot resolve', 'includeBuild(sharedBuildFolder)'],
    ['a script the scan cannot resolve', 'apply from: commonScript'],
    ['the parent of the root folder', 'def common = rootDir.parentFile'],
  ])('keeps the full checkout with a note when the settings name %s', (_shape, line) => {
    expect(coneOf({ 'apps/ledger/settings.gradle.kts': `${line}\n` })).toEqual({
      note: noteFor('settings.gradle.kts'),
    });
  });

  it('scans the build scripts of subprojects, untracked ones included', () => {
    const repository = createGitRepository({ 'apps/ledger/settings.gradle': "include 'api'\n" });
    writeFileSync(
      path.join(repository.root, 'apps', 'ledger', 'api.gradle'),
      "apply from: '../versions.gradle'\n",
    );

    expect(gradleHeadCone(repository.root, 'apps/ledger')).toEqual({ note: noteFor('api.gradle') });
  });
});
