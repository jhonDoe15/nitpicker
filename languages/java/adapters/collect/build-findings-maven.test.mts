import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import { createReuseProjects } from '../reuse/test-support/reuse-projects.mts';
import { fixtureGit } from '../../../../core/diff/git/test-support/git-repository.mts';
import { projectFilePaths } from '../../../../shared/project-files/project-files.mts';

const seen = vi.hoisted((): string[][] => []);

vi.mock('../../maven/maven-build.mts', () => ({
  runMavenPreset: () => ({ moduleDirs: [], failedModules: [] }),
}));
vi.mock('../metrics/java-duplicates.mts', () => ({ runJavaDuplicates: () => undefined }));
vi.mock('../design/design-modules.mts', () => ({ mavenDesignFindings: () => [] }));
vi.mock('../../builds/reuse-ahead/reuse-start.mts', () => ({
  startMavenReview: () => undefined,
}));
vi.mock('../../builds/java-modules.mts', () => ({
  mergedRoots: () => ({}),
  readModuleReport: (root: string) => {
    seen.push(projectFilePaths(root));
    writeFileSync(path.join(root, 'Late.java'), '');
    seen.push(projectFilePaths(root));
    return { findings: [], imports: undefined };
  },
}));

const { project } = createReuseProjects();

describe('buildFindings project listing of a Maven build', () => {
  it('lists the checkout once for the whole report read', async () => {
    const root = project({ 'pom.xml': '<project/>\n' });
    fixtureGit(root, ['init', '-q']);
    const { buildFindings } = await import('./build-findings.mts');

    buildFindings(root, {});

    expect(seen).toEqual([['pom.xml'], ['pom.xml']]);
  });
});
