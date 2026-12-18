import { rmSync, symlinkSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { commit, useGitFixtures } from '../../../../core/diff/git/test-support/git-repository.mts';
import { commitOf } from '../../../../core/diff/git/repository/base-ref.mts';
import { captureWorkingTree } from '../../../../core/diff/git/repository/git.mts';
import { type HeadBuild, type HeadCommit, gradleHeadCone } from './head-cone.mts';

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

const JAVA: HeadBuild = { preset: 'java', buildTool: undefined };
const LEDGER = 'apps/ledger';

function headOf({ root }: { readonly root: string }): HeadCommit {
  return { repositoryRoot: root, commitSha: commitOf(root, 'HEAD') ?? '' };
}

function coneOf(files: Readonly<Record<string, string>>, folder = LEDGER, build = JAVA): unknown {
  const repository = createGitRepository(files);
  return gradleHeadCone(headOf(repository), folder, build);
}

function linkedConeOf(link: string, target: string): unknown {
  const repository = createGitRepository({
    'apps/ledger/settings.gradle': "include 'api'\n",
    'apps/ledger/api/src/Ledger.java': 'class Ledger {}\n',
    'apps/shared/src/Money.java': 'class Money {}\n',
  });
  symlinkSync(target, path.join(repository.root, LEDGER, link));
  commit(repository.root, 'link');
  return gradleHeadCone(headOf(repository), LEDGER, JAVA);
}

function noteFor(script: string, reason = 'reads'): string {
  return `the head checkout of apps/ledger is a full checkout because apps/ledger/${script} ${reason} a path outside apps/ledger`;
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

  it('keeps the full checkout for a project with a settings file whose preset is not java', () => {
    const web = {
      'apps/ledger/settings.gradle': "rootProject.name = 'ledger'\n",
      'apps/ledger/tsconfig.json': '{ "extends": "../configs/tsconfig.base.json" }\n',
    };

    expect(coneOf(web, LEDGER, { preset: 'typescript', buildTool: undefined })).toEqual({});
    expect(coneOf(web, LEDGER, { preset: undefined, buildTool: undefined })).toEqual({});
    expect(coneOf(web)).toEqual({ cone: LEDGER });
  });

  it('keeps the full checkout for a folder with a settings file that nitpicker builds with Maven', () => {
    const settings = { 'apps/ledger/settings.gradle': "rootProject.name = 'ledger'\n" };
    const mavenWrapped = {
      ...settings,
      'apps/ledger/pom.xml': '<project/>\n',
      'apps/ledger/mvnw': '',
    };

    expect(coneOf(mavenWrapped)).toEqual({});
    expect(coneOf(settings, LEDGER, { preset: 'java', buildTool: 'maven' })).toEqual({});
    expect(coneOf({ ...mavenWrapped, 'apps/ledger/gradlew': '' })).toEqual({ cone: LEDGER });
  });

  it('picks the build from the head commit, not from uncommitted build files', () => {
    const repository = createGitRepository({
      'apps/ledger/settings.gradle': "rootProject.name = 'ledger'\n",
      'apps/ledger/pom.xml': '<project/>\n',
      'apps/ledger/mvnw': '',
    });
    const head = headOf(repository);
    rmSync(path.join(repository.root, LEDGER, 'mvnw'));
    writeFileSync(path.join(repository.root, LEDGER, 'gradlew'), '');

    expect(gradleHeadCone(head, LEDGER, JAVA)).toEqual({});
    commit(repository.root, 'gradle wrapper');
    expect(gradleHeadCone(headOf(repository), LEDGER, JAVA)).toEqual({ cone: LEDGER });
  });

  it.each([
    ['a parent folder in a path', "apply from: '../../gradle/common.gradle'"],
    ['a root project file outside the build', 'from(rootProject.file("../catalog.toml"))'],
    ['a sibling build', "includeFlat 'shared'"],
    ['an included build the scan cannot resolve', 'includeBuild(sharedBuildFolder)'],
    ['a script the scan cannot resolve', 'apply from: commonScript'],
    ['the parent of the root folder', 'def common = rootDir.parentFile'],
    ['the parent of the settings folder', 'apply from: "$settingsDir.parent/common.gradle"'],
    ['the parent of a root path', 'val common = rootDir.toPath().parent.resolve("common")'],
    ['the parent of an absolute root', 'def common = new File(rootDir.absoluteFile.parent, "c")'],
    ['the parent of a root path by its getter', 'def common = rootDir.toPath().getParent()'],
    ['the parent of the settings folder by its getter', 'val common = settingsDir.getParent()'],
    ['a sibling of the root path', 'val common = rootDir.toPath().resolveSibling("common")'],
  ])('keeps the full checkout with a note when the settings name %s', (_shape, line) => {
    expect(coneOf({ 'apps/ledger/settings.gradle.kts': `${line}\n` })).toEqual({
      note: noteFor('settings.gradle.kts'),
    });
  });

  it.each([
    ['a path resolved below the root', 'val generated = rootDir.toPath().resolve("gen")'],
    ['a file resolved below the settings folder', 'val api = settingsDir.resolve("api")'],
    ['a property whose name starts with parent', "ext.parentVersion = '1.0'"],
    ['a getter whose name starts with getParent', 'def owner = project.getParentName()'],
    ['a variable named parent', 'def parent = file("src")'],
  ])('gives the cone to settings that name %s', (_shape, line) => {
    expect(coneOf({ 'apps/ledger/settings.gradle.kts': `${line}\n` })).toEqual({ cone: LEDGER });
  });

  it('scans the build scripts of subprojects as the captured head commit holds them', () => {
    const repository = createGitRepository({ 'apps/ledger/settings.gradle': "include 'api'\n" });
    const head = headOf(repository);
    writeFileSync(
      path.join(repository.root, 'apps', 'ledger', 'api.gradle'),
      "apply from: '../versions.gradle'\n",
    );

    expect(gradleHeadCone(head, LEDGER, JAVA)).toEqual({ cone: LEDGER });
    const captured = { ...head, commitSha: captureWorkingTree(repository.root, head.commitSha) };
    expect(gradleHeadCone(captured, LEDGER, JAVA)).toEqual({ note: noteFor('api.gradle') });
  });

  it('reads each build script as the head commit holds it, not as it stands on disk', () => {
    const repository = createGitRepository({
      'apps/ledger/settings.gradle': "include 'api'\n",
      'apps/ledger/api/build.gradle': "apply from: '../../versions.gradle'\n",
    });
    const head = headOf(repository);
    const settings = path.join(repository.root, LEDGER, 'settings.gradle');
    writeFileSync(settings, "includeFlat 'shared'\n");
    writeFileSync(path.join(repository.root, LEDGER, 'api', 'build.gradle'), '');

    expect(gradleHeadCone(head, LEDGER, JAVA)).toEqual({ note: noteFor('api/build.gradle') });
    commit(repository.root, 'reaching settings, clean subproject');
    expect(gradleHeadCone(headOf(repository), LEDGER, JAVA)).toEqual({
      note: noteFor('settings.gradle'),
    });
    writeFileSync(settings, "include 'api'\n");
    expect(gradleHeadCone(headOf(repository), LEDGER, JAVA)).toEqual({
      note: noteFor('settings.gradle'),
    });
  });

  it('keeps the full checkout, with a note, for a build script too large to read', () => {
    const large = `// ${'x'.repeat(1_000_000)}\n`;

    expect(
      coneOf({ 'apps/ledger/settings.gradle': "include 'api'\n", 'apps/ledger/api.gradle': large }),
    ).toEqual({ note: noteFor('api.gradle', 'may read') });
    expect(
      coneOf({ 'apps/ledger/settings.gradle': "include 'api'\n", 'apps/ledger/api.gradle': '' }),
    ).toEqual({ cone: LEDGER });
  });

  it('keeps the full checkout for an untracked link the captured head commit holds', () => {
    const repository = createGitRepository({ 'apps/ledger/settings.gradle': "include 'api'\n" });
    const head = headOf(repository);
    symlinkSync('../shared/src', path.join(repository.root, LEDGER, 'linked'));

    expect(gradleHeadCone(head, LEDGER, JAVA)).toEqual({ cone: LEDGER });
    const captured = { ...head, commitSha: captureWorkingTree(repository.root, head.commitSha) };
    expect(gradleHeadCone(captured, LEDGER, JAVA)).toEqual({
      note: noteFor('linked', 'links to'),
    });
  });

  it('keeps the full checkout, with a note, for a tracked link to a path outside the folder', () => {
    expect(linkedConeOf('api/src/money', '../../../shared/src')).toEqual({
      note: noteFor('api/src/money', 'links to'),
    });
    expect(linkedConeOf('money', '/opt/shared/src')).toEqual({
      note: noteFor('money', 'links to'),
    });
  });

  it('keeps the cone for a tracked link that stays inside the folder', () => {
    expect(linkedConeOf('api/src/money', '../../../ledger/api/src')).toEqual({ cone: LEDGER });
  });
});
