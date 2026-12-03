import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { zipOf } from '../../../../shared/test-support/archives/zip-writer.mts';
import { GOOGLE_CHECKS } from './fake-jdk.mts';

type MavenAnswer = { readonly status: number; readonly stdout: string; readonly stderr: string };

function touch(file: string, text = ''): void {
  mkdirSync(path.dirname(file), { recursive: true });
  writeFileSync(file, text);
}

function toolClasspaths(argumentsList: readonly string[]): void {
  const directory = path.dirname(argumentsList[argumentsList.indexOf('--file') + 1] ?? '');
  const jar = path.join(directory, 'fake-tool.jar');
  touch(jar);
  for (const entry of readdirSync(directory, { withFileTypes: true })) {
    if (entry.isDirectory()) {
      const own =
        entry.name === 'checkstyle' ? checkstyleJar(path.join(directory, entry.name)) : jar;
      touch(path.join(directory, entry.name, 'classpath.txt'), own ?? jar);
    }
  }
}

// The Checkstyle tool resolves to a real jar named for the pinned version, because the
// Maven lint step now reads google_checks.xml from it directly.
function checkstyleJar(directory: string): string | undefined {
  const pom = path.join(directory, 'pom.xml');
  const version = existsSync(pom)
    ? /<groupId>com\.puppycrawl\.tools<\/groupId><artifactId>checkstyle<\/artifactId>\s*<version>([^<]+)</u.exec(
        readFileSync(pom, 'utf8'),
      )?.[1]
    : undefined;
  if (version === undefined) {
    return undefined;
  }
  // Outside the staging directory, which the tools cache renames once resolved.
  const jar = path.join(path.dirname(directory), '..', `checkstyle-${version}.jar`);
  writeFileSync(jar, zipOf({ 'google_checks.xml': GOOGLE_CHECKS }));
  return jar;
}

function classesOf(sourceRoot: string, classesRoot: string): void {
  if (existsSync(sourceRoot)) {
    for (const file of readdirSync(sourceRoot, { recursive: true, encoding: 'utf8' })) {
      if (file.endsWith('.java')) {
        touch(path.join(classesRoot, file.replace(/\.java$/u, '.class')), 'class');
      }
    }
  }
}

function surefireReports(cwd: string): void {
  const results = path.join(cwd, 'test-results/test');
  if (existsSync(results)) {
    const reports = path.join(cwd, 'target/surefire-reports');
    mkdirSync(reports, { recursive: true });
    touch(path.join(cwd, 'target/nitpicker-jacoco.exec'), 'recorded');
    cpSync(results, reports, { recursive: true });
  }
}

function build(valueOf: (prefix: string) => string | undefined, cwd: string): MavenAnswer {
  if (existsSync(path.join(cwd, 'MAVEN_FAIL'))) {
    return {
      status: 1,
      stdout: `[ERROR] ${readFileSync(path.join(cwd, 'MAVEN_FAIL'), 'utf8')}`,
      stderr: '',
    };
  }
  const output = (valueOf('-DoutputFile=') ?? '')
    .replace(/\$\{project\.groupId\}/u, 'demo')
    .replace(/\$\{project\.artifactId\}/u, 'demo');
  touch(output);
  mkdirSync(path.join(cwd, 'target/classes'), { recursive: true });
  mkdirSync(path.join(cwd, 'target/test-classes'), { recursive: true });
  if (existsSync(path.join(cwd, 'MAIN_CLASSES'))) {
    classesOf(path.join(cwd, 'src/main/java'), path.join(cwd, 'target/classes'));
    classesOf(path.join(cwd, 'src/test/java'), path.join(cwd, 'target/test-classes'));
  }
  surefireReports(cwd);
  return { status: 0, stdout: '', stderr: '' };
}

export function runFakeMaven({
  args: argumentsList,
  cwd,
}: {
  readonly args: readonly string[];
  readonly cwd: string;
}): MavenAnswer {
  function valueOf(prefix: string): string | undefined {
    return argumentsList.find((argument) => argument.startsWith(prefix))?.slice(prefix.length);
  }
  function mentions(goal: string): boolean {
    return argumentsList.some((argument) => argument.includes(goal));
  }
  if (mentions(':effective-pom')) {
    touch(valueOf('-Doutput=') ?? '', readFileSync(path.join(cwd, 'pom.xml'), 'utf8'));
  } else if (mentions(':build-classpath')) {
    toolClasspaths(argumentsList);
  } else {
    return build(valueOf, cwd);
  }
  return { status: 0, stdout: '', stderr: '' };
}

export const fakeMavenCommand: string = fileURLToPath(import.meta.url);
