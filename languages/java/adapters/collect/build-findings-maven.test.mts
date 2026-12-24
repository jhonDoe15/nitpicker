import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildFindings } from './build-findings.mts';
import { createReuseProjects } from '../reuse/test-support/reuse-projects.mts';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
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
};

function noticeStep(step: string) {
  return { step, tool: 'design', label: `The ${step} check`, unchecked: 'finds nothing' };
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
        runDuplicates: () => undefined,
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
});

describe('buildFindings engine notices of a Maven build', () => {
  it('reports the engine steps that did not run in its own process', () => {
    const root = project({ 'pom.xml': '<project/>\n' });

    const report = buildFindings(
      root,
      {},
      {
        runMavenPreset: () => FINISHED_MAVEN_RUN,
        runDuplicates: () => undefined,
        readModuleReport: () => {
          noteMissingEngine(noticeStep('left-out'));
          noteFailedEngine(noticeStep('broken'), 'nitpicker-engine', { status: 2, stderr: 'boom' });
          return { findings: [], imports: undefined };
        },
      },
    );

    expect(JSON.stringify(report.runNotes)).toContain('The left-out check');
    expect(report.findings).toEqual([
      expect.objectContaining({
        rule: 'engine-unavailable',
        message: expect.stringContaining('boom'),
      }),
    ]);
  });
});
