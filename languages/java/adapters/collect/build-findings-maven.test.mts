import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { buildFindings } from './build-findings.mts';
import { createReuseProjects } from '../reuse/test-support/reuse-projects.mts';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';

const { project } = createReuseProjects();

describe('buildFindings project listing of a Maven build', () => {
  it('lists the checkout once for the whole report read', () => {
    const seen: string[][] = [];
    const root = project({ 'pom.xml': '<project/>\n' });
    fixtureGit(root, ['init', '-q']);

    buildFindings(
      root,
      {},
      {
        runMavenPreset: () => ({
          moduleDirs: [],
          failedModules: [],
          complete: true,
          formatAdvice: undefined,
          testsFailures: [],
          notAffected: [],
          unseenModules: false,
          buildIndexReport: 'absent.json',
        }),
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
