import type { SpawnSyncReturns } from 'node:child_process';
import {
  chmodSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  utimesSync,
  writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterEach, describe, expect, it, type Mock, vi } from 'vitest';

type RemoveSync = typeof import('node:fs').rmSync;
type StatSync = typeof import('node:fs').statSync;
type FsMock = {
  rmSync: Mock<RemoveSync>;
  actualRmSync: RemoveSync | undefined;
  statSync: Mock<StatSync>;
};

const OUT_OF_MEMORY = new RegExp(
  [
    String.raw`^The Gradle daemon or one of its JVMs ran out of memory on a machine with [\d.]+ GB, `,
    String.raw`where nitpicker runs \d+ tool JVMs? at once next to the daemon: `,
    String.raw`lower the daemon heap \(-Xmx in org\.gradle\.jvmargs\) or org\.gradle\.workers\.max `,
    String.raw`in gradle\.properties, or run on a larger machine\.$`,
  ].join(''),
  'u',
);

const fsMock = vi.hoisted((): FsMock => ({
  rmSync: vi.fn<RemoveSync>(),
  actualRmSync: undefined,
  statSync: vi.fn<StatSync>(),
}));

vi.mock('node:fs', async (importOriginal) => {
  const actual = await importOriginal<typeof import('node:fs')>();
  fsMock.actualRmSync = actual.rmSync;
  fsMock.rmSync.mockImplementation(actual.rmSync);
  fsMock.statSync.mockImplementation(actual.statSync);
  return { ...actual, rmSync: fsMock.rmSync, statSync: fsMock.statSync };
});

import { buildFindings } from './build-findings.mts';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
import { ageTree } from '../../../../core/diff/git/test-support/projects/project-fixtures.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';
import {
  projectWithReports,
  removeTemporaryReportProjects,
} from '../reporting/__tests__/java-report-project.mts';
import { reportBaseOf, rootReports } from '../test-support/report-base.mts';
import {
  fieldOf,
  fieldsOf,
  messageOf,
  parseJson,
  textOf,
  textsOf,
} from '../../../../shared/values/readers.mts';

const roots: string[] = [];
const DAEMON_DISAPPEARED =
  'Gradle build daemon disappeared unexpectedly (it may have been killed or may have crashed)';
const REPORT_PREFIX = '-Pnitpicker.reportDir=';

function spawnReturn(envelope: {
  readonly status: number;
  readonly stdout?: string;
  readonly stderr?: string;
}): SpawnSyncReturns<string> {
  return {
    pid: 1,
    output: ['', '', ''],
    stdout: JSON.stringify({ stdout: '', stderr: '', ...envelope }),
    stderr: '',
    status: 0,
    signal: null,
  };
}

function gradleProject(): string {
  const root = mkdtempSync(path.join(tmpdir(), 'nitpicker-build-findings-'));
  roots.push(root);
  writeFileSync(path.join(root, 'settings.gradle'), '');
  return root;
}

function reportDirFrom(options: unknown): string {
  const args = textsOf(fieldOf(parseJson(textOf(fieldOf(options, 'input'))), 'args'));
  const flag = args.find((entry) => entry.startsWith(REPORT_PREFIX));
  if (flag === undefined) {
    throw new Error('Expected -Pnitpicker.reportDir argument');
  }
  return flag.slice(REPORT_PREFIX.length);
}

function writeEmptyModuleReport(reportBase: string): void {
  const moduleRoot = path.join(reportBase, 'root');
  mkdirSync(moduleRoot, { recursive: true });
  writeFileSync(
    path.join(reportBase, 'modules.json'),
    JSON.stringify([{ key: 'root', path: ':', dir: '' }]),
  );
  writeFileSync(
    path.join(moduleRoot, 'manifest.json'),
    JSON.stringify({ sourceRoots: [], testSourceRoots: [], resourceRoots: [] }),
  );
}

function failReportRemoval(code: string, message: string): void {
  const actual = fsMock.actualRmSync;
  fsMock.rmSync.mockImplementation((target, options) => {
    const targetPath = String(target);
    if (path.basename(targetPath).startsWith('nitpicker-java-reports-')) {
      roots.push(targetPath);
      throw Object.assign(new Error(message), { code });
    }
    actual?.(target, options);
  });
}

afterEach(() => {
  fsMock.rmSync.mockReset();
  if (fsMock.actualRmSync !== undefined) {
    fsMock.rmSync.mockImplementation(fsMock.actualRmSync);
  }
  for (const root of roots.splice(0)) {
    fsMock.actualRmSync?.(root, { recursive: true, force: true });
  }
  removeTemporaryReportProjects();
});

describe('buildFindings report cleanup', () => {
  it('keeps the Gradle memory failure when removing the temporary report folder fails', () => {
    const projectRoot = gradleProject();
    failReportRemoval('ENOTEMPTY', 'ENOTEMPTY: directory not empty, rmdir');

    let caught: unknown;
    try {
      buildFindings(projectRoot, {
        gradle: 'gradle',
        spawn: () => spawnReturn({ status: 1, stderr: DAEMON_DISAPPEARED }),
      });
    } catch (error) {
      caught = error;
    }

    const message = messageOf(caught);
    expect(message.split('\n')).toEqual([
      `Java preset failed on your change: ${DAEMON_DISAPPEARED}`,
      expect.stringMatching(OUT_OF_MEMORY),
    ]);
    expect(message).not.toContain('ENOTEMPTY');
  });

  it('returns findings when Gradle succeeds even if removing the temporary report folder fails', () => {
    const projectRoot = gradleProject();
    failReportRemoval('EACCES', 'EACCES: permission denied, rmdir');

    const report = buildFindings(projectRoot, {
      gradle: 'gradle',
      spawn: (_command, _args, options) => {
        writeEmptyModuleReport(reportDirFrom(options));
        return spawnReturn({ status: 0 });
      },
    });

    expect(report.findings).toEqual([]);
  });

  it('returns findings for a budget without a command timeout', () => {
    const report = buildFindings(gradleProject(), {
      gradle: 'gradle',
      budget: {},
      spawn: (_command, _args, options) => {
        writeEmptyModuleReport(reportDirFrom(options));
        return spawnReturn({ status: 0 });
      },
    });

    expect(report.findings).toEqual([]);
  });
});

const SOURCE_FOLDER = 'src/main/java/demo';
const JUST_WRITTEN = 4_000_000_000;
const STATS_TO_SEE_AND_RELIST_ONE_FOLDER = 2;
const FOLDERS_ASKED_ABOUT = ['src/main/java', '.'];

function statsAfterGradle(): {
  readonly folder: string;
  readonly calls: readonly Parameters<StatSync>[];
} {
  const root = projectWithReports();
  writeFileSync(path.join(root, 'settings.gradle'), '');
  writeFileSync(path.join(root, '.gitignore'), 'gradle-reports/\n');
  fixtureGit(root, ['init', '-q']);
  ageTree(root);
  projectFilePaths(root);
  const exited = { calls: 0 };
  buildFindings(root, {
    gradle: 'gradle',
    spawn: (_command, _args, options) => {
      cpSync(reportBaseOf(root), reportDirFrom(options), { recursive: true });
      writeFileSync(path.join(root, SOURCE_FOLDER, 'Generated.java'), '');
      utimesSync(path.join(root, SOURCE_FOLDER), JUST_WRITTEN, JUST_WRITTEN);
      exited.calls = fsMock.statSync.mock.calls.length;
      return spawnReturn({ status: 0 });
    },
  });
  const calls = fsMock.statSync.mock.calls.slice(exited.calls);
  return { folder: path.join(root, ...SOURCE_FOLDER.split('/')), calls };
}

describe('buildFindings project listing', () => {
  it('checks the folder Gradle wrote to once for each folder the report read asks about', () => {
    const { folder, calls } = statsAfterGradle();
    const folderStats = calls.filter(([file]) => file === folder);

    expect(folderStats).toHaveLength(
      STATS_TO_SEE_AND_RELIST_ONE_FOLDER * FOLDERS_ASKED_ABOUT.length,
    );
  });
});

const ENGINE_DONE = 'engine-done';
const ENGINE_PAUSE_MS = 400;

/** A stand-in engine binary that takes a while, then writes each module's report and a marker. */
function slowEngine(): {
  readonly binary: string;
  readonly javaHome: string;
  readonly done: string;
} {
  const home = mkdtempSync(path.join(tmpdir(), 'nitpicker-slow-engine-'));
  roots.push(home);
  const binary = path.join(home, 'nitpicker-engine');
  const done = path.join(home, ENGINE_DONE);
  writeFileSync(
    binary,
    [
      `#!${process.execPath}`,
      "const { readFileSync, writeFileSync } = require('node:fs');",
      `Atomics.wait(new Int32Array(new SharedArrayBuffer(4)), 0, 0, ${String(ENGINE_PAUSE_MS)});`,
      "const request = JSON.parse(readFileSync(process.argv[3], 'utf8'));",
      'const degraded = { oversizedMethods: 0, timeBudgetExceeded: true };',
      'for (const { output } of request.modules) {',
      '  writeFileSync(output, JSON.stringify({ classes: 1, degraded }));',
      '}',
      `writeFileSync(${JSON.stringify(done)}, '');`,
    ].join('\n'),
  );
  chmodSync(binary, 0o755);
  mkdirSync(path.join(home, 'jdk', 'jmods'), { recursive: true });
  return { binary, javaHome: path.join(home, 'jdk'), done };
}

/** The reports of `projectWithReports`, with the effects rules left to the engine as Gradle does. */
function writeEffectsModuleReport(projectRoot: string, reportBase: string, javaHome: string): void {
  cpSync(reportBaseOf(projectRoot), reportBase, { recursive: true });
  const moduleRoot = path.join(reportBase, 'root');
  const manifest = path.join(moduleRoot, 'manifest.json');
  const input = path.join(moduleRoot, 'effects-engine-input.txt');
  writeFileSync(
    manifest,
    JSON.stringify({ ...fieldsOf(parseJson(readFileSync(manifest, 'utf8'))), effects: true }),
  );
  writeFileSync(input, `main ${moduleRoot}/classes\n`);
  writeFileSync(
    path.join(moduleRoot, 'effects-engine.json'),
    JSON.stringify({ input, output: path.join(moduleRoot, 'effects.json'), javaHome }),
  );
}

function buildBesideEngine({ checkstyle = true }: { readonly checkstyle?: boolean } = {}) {
  const projectRoot = projectWithReports();
  if (!checkstyle) {
    rmSync(path.join(rootReports(projectRoot), 'checkstyle.xml'));
  }
  writeFileSync(path.join(projectRoot, 'settings.gradle'), '');
  const engine = slowEngine();
  const listedAtExit: string[][] = [];
  const run = () =>
    buildFindings(projectRoot, {
      gradle: 'gradle',
      environment: { NITPICKER_ENGINE: engine.binary },
      spawn: (_command, _args, options) => {
        writeEffectsModuleReport(projectRoot, reportDirFrom(options), engine.javaHome);
        listedAtExit.push(projectFilePaths(projectRoot));
        return spawnReturn({ status: 0 });
      },
    });
  return { projectRoot, engine, listedAtExit, run };
}

describe('buildFindings with the effects engine beside the report read', () => {
  it('merges the effects reports, a run out of time included, and writes nothing into the project', () => {
    const { projectRoot, listedAtExit, run } = buildBesideEngine();

    const rules = run().findings.map(({ rule }) => rule);

    expect(rules.filter((rule) => rule.startsWith('effects'))).toEqual(['effects-degraded']);
    expect(projectFilePaths(projectRoot)).toEqual(listedAtExit[0]);
  });

  it('waits for the engine before it passes on a read that failed', () => {
    const { engine, run } = buildBesideEngine({ checkstyle: false });

    expect(run).toThrow(/^The java preset found no Checkstyle report for project :$/u);
    expect(existsSync(engine.done)).toBe(true);
  });
});

describe('buildFindings under the kotlin preset', () => {
  it('asks for the Kotlin plugin when the Gradle build reports no Kotlin module', () => {
    const projectRoot = gradleProject();

    expect(() =>
      buildFindings(projectRoot, {
        gradle: 'gradle',
        policy: { preset: 'kotlin' },
        spawn: (_command, _args, options) => {
          writeEmptyModuleReport(reportDirFrom(options));
          return spawnReturn({ status: 0 });
        },
      }),
    ).toThrow(
      'The kotlin preset needs a project that applies the Kotlin plugin (org.jetbrains.kotlin.jvm, org.jetbrains.kotlin.multiplatform or org.jetbrains.kotlin.android for Gradle, kotlin-maven-plugin for Maven); this one does not',
    );
  });
});
