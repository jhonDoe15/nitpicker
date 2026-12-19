import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import path from 'node:path';
import { collectJavaFindings } from '../../../java-diff.mts';

export type Build = 'gradle' | 'maven';
export type CpdRun = {
  readonly rows: readonly string[];
  readonly logs: readonly string[];
  readonly notices: readonly string[];
};

const MAVEN: Build = 'maven';
const POM = `<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>cpd</groupId>
  <artifactId>cpd</artifactId>
  <version>1.0</version>
  <properties>
    <maven.compiler.release>21</maven.compiler.release>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
</project>
`;
const GRADLE = `plugins { id 'java' }
repositories { mavenCentral() }
`;

const FIRST_FACTOR = 3;

function copyOf(name: string, pkg: string): string {
  const steps = Array.from(
    { length: 8 },
    (_, index) =>
      `        total = total * ${String(index + FIRST_FACTOR)} + values[${String(index)}] % 7;`,
  );
  return [
    `package ${pkg};`,
    '',
    `public class ${name} {`,
    '    public int mix(int[] values) {',
    '        int total = 0;',
    ...steps,
    '        return total;',
    '    }',
    '}',
    '',
  ].join('\n');
}

function writeSources(root: string): void {
  const demo = path.join(root, 'src/main/java/demo');
  const outside = path.join(root, 'shared/more');
  mkdirSync(demo, { recursive: true });
  mkdirSync(outside, { recursive: true });
  writeFileSync(path.join(demo, 'Left.java'), copyOf('Left', 'demo'));
  writeFileSync(path.join(outside, 'Right.java'), copyOf('Right', 'demo.more'));
  symlinkSync(outside, path.join(demo, 'more'), 'dir');
}

type Folders = { readonly root: string; readonly reports: string };

function projectOf(build: Build, workspace: string): Folders {
  const parent = mkdtempSync(path.join(workspace, 'run-'));
  const root = path.join(parent, 'project');
  const reports = path.join(parent, 'reports');
  mkdirSync(root);
  mkdirSync(reports);
  if (build === MAVEN) {
    writeFileSync(path.join(root, 'pom.xml'), POM);
  } else {
    writeFileSync(path.join(root, 'settings.gradle'), "rootProject.name = 'cpd'\n");
    writeFileSync(path.join(root, 'build.gradle'), GRADLE);
  }
  writeSources(root);
  return { root, reports };
}

function noticesUnder(directory: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name.startsWith('engine-notice-'))
    .map((entry) => entry.name)
    .sort();
}

function logsUnder(directory: string): string[] {
  return readdirSync(directory, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && entry.name === 'cpd-engine-log.txt')
    .map((entry) => readFileSync(path.join(entry.parentPath, entry.name), 'utf8'));
}

export function runCpd(
  build: Build,
  command: string,
  workspace: string,
  environment: Record<string, string | undefined>,
): CpdRun {
  const { root: project, reports } = projectOf(build, workspace);
  const findings = collectJavaFindings(project, {
    ...(build === MAVEN ? { maven: command } : { gradle: command }),
    policy: { javaStyle: 'none' },
    reportDirectory: reports,
    environment,
  });
  const rows = findings
    .filter(({ tool }) => tool === 'duplicates')
    .map(
      ({ rule, path: file, location, message }) =>
        `${rule} ${path.basename(file)} ${JSON.stringify(location)} ${message}`,
    )
    .sort();
  const folder = build === MAVEN ? project : reports;
  return { rows, logs: logsUnder(folder), notices: noticesUnder(folder) };
}
