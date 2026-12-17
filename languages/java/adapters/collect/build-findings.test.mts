import type { SpawnSyncReturns } from 'node:child_process';
import { cpSync, mkdirSync, mkdtempSync, writeFileSync } from 'node:fs';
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
import { reportBaseOf } from '../test-support/report-base.mts';
import {
  fieldOf,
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
});

const SOURCE_FOLDER = 'src/main/java/demo';
const STATS_TO_SEE_AND_RELIST_ONE_FOLDER = 2;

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
      exited.calls = fsMock.statSync.mock.calls.length;
      return spawnReturn({ status: 0 });
    },
  });
  const calls = fsMock.statSync.mock.calls.slice(exited.calls);
  return { folder: path.join(root, ...SOURCE_FOLDER.split('/')), calls };
}

describe('buildFindings project listing', () => {
  it('checks the folder Gradle wrote to once for the whole report read', () => {
    const { folder, calls } = statsAfterGradle();
    const folderStats = calls.filter(([file]) => file === folder);

    expect(folderStats).toHaveLength(STATS_TO_SEE_AND_RELIST_ONE_FOLDER);
  });
});
