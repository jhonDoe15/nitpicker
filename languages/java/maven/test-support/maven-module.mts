import path from 'node:path';
import type { MavenModule } from '../typed/maven-values.mts';

export function mavenModule(fields: Partial<MavenModule> = {}): MavenModule {
  const { basedir = '/project' } = fields;
  const buildDirectory = path.join(basedir, 'target');
  return {
    basedir,
    pomFile: path.join(basedir, 'pom.xml'),
    coordinates: 'demo:app:1',
    packaging: 'jar',
    parallelPlugins: true,
    buildDirectory,
    outputDirectory: path.join(buildDirectory, 'classes'),
    testOutputDirectory: path.join(buildDirectory, 'test-classes'),
    sourceRoots: [],
    testSourceRoots: [],
    resourceRoots: [],
    outsideSourceRoots: [],
    surefireReports: path.join(buildDirectory, 'surefire-reports'),
    failsafeReports: path.join(buildDirectory, 'failsafe-reports'),
    runsFailsafe: false,
    testJvmArgs: [],
    integrationTestJvmArgs: [],
    jacocoDestFiles: [],
    jacocoAgentVersion: undefined,
    published: false,
    archunitIncludes: undefined,
    compiler: undefined,
    requires: [],
    links: { artifacts: [], paths: [] },
    kotlin: undefined,
    ...fields,
  };
}
