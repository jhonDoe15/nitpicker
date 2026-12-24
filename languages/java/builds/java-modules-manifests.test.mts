import { writeFileSync, mkdirSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { temporaryRootMaker } from '../../../core/test-support/temporary-roots.mts';
import { mavenReportProjects, mergedRoots } from './java-modules.mts';

const REPORT_DIRECTORY = 'target/nitpicker';
const temporary = temporaryRootMaker('nitpicker-java-manifests-');

describe('the module manifests of a Maven run', () => {
  it('refuses a report directory outside the module', () => {
    const root = temporary();

    expect(() => mergedRoots(root, [root], '../elsewhere')).toThrow(
      `The Maven report directory ../elsewhere is outside ${root}`,
    );
  });

  it('lists the one project of a build whose only module is the project root', () => {
    const root = temporary();
    mkdirSync(path.join(root, REPORT_DIRECTORY), { recursive: true });
    writeFileSync(
      path.join(root, REPORT_DIRECTORY, 'manifest.json'),
      JSON.stringify({ sourceRoots: ['src/main/java'] }),
    );

    expect(mavenReportProjects(root, [root], REPORT_DIRECTORY)).toEqual([
      {
        qualifier: '',
        reportRoot: path.join(root, REPORT_DIRECTORY),
        sourceRoots: ['src/main/java'],
        kotlinSourceRoots: [],
        testSourceRoots: [],
        kotlinTestSourceRoots: [],
        kotlinExcludedFiles: [],
        resourceRoots: [],
      },
    ]);
  });
});
