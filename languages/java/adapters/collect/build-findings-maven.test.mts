import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildFindings } from './build-findings.mts';
import { createReuseProjects } from '../reuse/test-support/reuse-projects.mts';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
import {
  ENGINE_UNAVAILABLE_RULE,
  NO_ENGINE_REASON,
} from '../../../../shared/engine/notices/engine-notices.mts';
import {
  noteMissingEngine,
  noteFailedEngine,
} from '../../../../shared/engine/notices/notice-scope.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';

const { project } = createReuseProjects();

const FINISHED_MAVEN_RUN = {
  moduleDirs: [],
  failedModules: [],
  complete: true,
  formatAdvice: undefined,
  testsFailures: [],
  notAffected: [],
  unseenModules: false,
  buildIndexReport: 'absent.json',
  awaitBuildIndex: () => undefined,
};

const IDLE_PARTS = {
  run: { aside: false },
  joins: { awaitDuplicates: () => undefined, classUses: () => undefined },
};

function noticeStep(step: string, unchecked: string) {
  return { step, tool: 'design', label: 'Design', unchecked };
}

function filesOfModulesAfterLateWrite(root: string): string[] {
  const seen: string[] = [];
  buildFindings(
    root,
    {},
    {
      runMavenPreset: () => FINISHED_MAVEN_RUN,
      startParts: () => IDLE_PARTS,
      readModuleReport: (checkout) => {
        writeFileSync(path.join(checkout, 'two', 'Late.java'), '');
        seen.push(...['one', 'two'].flatMap((name) => projectFilePaths(path.join(checkout, name))));
        return { findings: [], imports: undefined };
      },
    },
  );
  return seen;
}

describe('buildFindings project listing of a Maven build', () => {
  it('lists the checkout once for the whole report read', () => {
    const seen: string[][] = [];
    const root = project({ 'pom.xml': '<project/>\n' });
    fixtureGit(root, ['init', '-q']);

    buildFindings(
      root,
      {},
      {
        runMavenPreset: () => FINISHED_MAVEN_RUN,
        startParts: () => IDLE_PARTS,
        readModuleReport: (checkout) => {
          seen.push(projectFilePaths(checkout));
          writeFileSync(path.join(checkout, 'Late.java'), '');
          seen.push(projectFilePaths(checkout));
          return { findings: [], imports: undefined };
        },
      },
    );

    expect(seen).toEqual([['pom.xml'], ['pom.xml']]);
  });

  it('has listed every module before the report asks about the first one', () => {
    const root = project({ 'pom.xml': '<project/>\n', 'one/A.java': '', 'two/B.java': '' });
    fixtureGit(root, ['init', '-q']);

    expect(filesOfModulesAfterLateWrite(root)).toEqual(['A.java', 'B.java']);
  });

  it('lists nothing ahead outside a repository', () => {
    const root = project({ 'pom.xml': '<project/>\n', 'one/A.java': '', 'two/B.java': '' });

    expect(filesOfModulesAfterLateWrite(root)).toEqual(['A.java', 'B.java', 'Late.java']);
  });
});

describe('buildFindings engine notices of a Maven build', () => {
  it('reports the engine steps that did not run in its own process', () => {
    const root = project({ 'pom.xml': '<project/>\n' });

    const report = buildFindings(
      root,
      {},
      {
        runMavenPreset: () => FINISHED_MAVEN_RUN,
        startParts: () => IDLE_PARTS,
        readModuleReport: () => {
          noteMissingEngine(noticeStep('left-out', 'Left-out rows'));
          noteFailedEngine(noticeStep('broken', 'Broken rows'), 'nitpicker-engine', {
            status: 2,
            stderr: 'boom',
          });
          return { findings: [], imports: undefined };
        },
      },
    );

    const instead =
      'nitpicker does not start Design in their place; install or fix the engine to check them.';
    expect(report.runNotes).toEqual([
      {
        tool: 'design',
        message: `Left-out rows did not run: ${NO_ENGINE_REASON}. ${instead}`,
      },
    ]);
    expect(report.findings).toEqual([
      {
        tool: 'design',
        rule: ENGINE_UNAVAILABLE_RULE,
        path: '.',
        identity: 'engine-unavailable:broken',
        message: `Broken rows did not run: the engine failed: nitpicker-engine ended with status 2: boom. ${instead}`,
        classification: 'tool-error',
      },
    ]);
  });
});

describe('buildFindings build index of a Maven build', () => {
  it('waits for the index before it settles findings by it', () => {
    const root = project({ 'pom.xml': '<project/>\n', 'A.java': '' });
    const buildIndexReport = path.join(root, 'build-index.json');
    const bounded = { source: path.join(root, 'A.java'), line: 4 };
    const settled = {
      tool: 'errorprone',
      rule: 'ThreadLocalUsage',
      path: 'A.java',
      message: 'settled',
      location: { line: 4 },
    };
    const joins: unknown[] = [];
    function awaitBuildIndex(): void {
      writeFileSync(buildIndexReport, JSON.stringify({ boundedThreadLocals: [bounded] }));
    }

    const report = buildFindings(
      root,
      {},
      {
        runMavenPreset: () => ({ ...FINISHED_MAVEN_RUN, buildIndexReport, awaitBuildIndex }),
        startParts: () => IDLE_PARTS,
        readModuleReport: (_checkout, _run, options) => {
          joins.push(options['awaitEngineReports']);
          return { findings: [settled], imports: undefined };
        },
      },
    );

    expect(report.findings).toEqual([]);
    expect(joins).toEqual([awaitBuildIndex]);
  });
});

describe('buildFindings engine setting', () => {
  it.each([
    ['off', { NITPICKER_ENGINE: 'off' }],
    ['', {}],
  ])(
    'hands the setting %j of the run to the steps that read the policy',
    (setting, environment) => {
      const seen: unknown[] = [];

      buildFindings(
        project({ 'pom.xml': '<project/>\n' }),
        { environment },
        {
          runMavenPreset: () => FINISHED_MAVEN_RUN,
          startParts: () => IDLE_PARTS,
          readModuleReport: (_checkout, _run, options) => {
            seen.push(options['engineSetting']);
            return { findings: [], imports: undefined };
          },
        },
      );

      expect(seen).toEqual([setting]);
    },
  );
});
