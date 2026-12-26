import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { textOf } from '../../../shared/values/readers.mts';
import { insideFolder } from '../../../shared/paths/contained-path.mts';

const MAVEN = 'maven';
const GRADLE = 'gradle';
const MAVEN_WRAPPER = 'mvnw';
const GRADLE_WRAPPER = 'gradlew';

export const GRADLE_DIRECTORY = path.resolve(import.meta.dirname, '../gradle');
export const INIT_SCRIPT = path.join(GRADLE_DIRECTORY, 'nitpicker.init.gradle');
export const GRADLE_BUILD_FILES = [
  'settings.gradle',
  'settings.gradle.kts',
  'build.gradle',
  'build.gradle.kts',
];

export type PinnedTools = Readonly<Record<string, string>>;

export function readPinnedTools(initScript: string = INIT_SCRIPT): PinnedTools {
  const block = /def pinned = \[([^\]]*)\]/u.exec(readFileSync(initScript, 'utf8'));
  const pinned: Record<string, string> = Object.fromEntries(
    [...(block?.[1] ?? '').matchAll(/(\w+)\s*:\s*'([^']+)'/gu)].map((match) => [
      textOf(match[1]),
      textOf(match[2]),
    ]),
  );
  if (Object.keys(pinned).length === 0) {
    throw new Error(`No pinned tool versions found in ${initScript}`);
  }
  return pinned;
}

export function buildRunsPreset(
  buildTool: string | undefined,
  preset: string | undefined,
): boolean {
  return buildTool === GRADLE || preset !== 'kotlin';
}

const PIT_MUTATOR = /^'[A-Z_]+'$/u;

export function readPitMutators(initScript: string = INIT_SCRIPT): string[] {
  const block = /def pitMutators = \[([^\]]*)\]/u.exec(readFileSync(initScript, 'utf8'));
  const entries = (block?.[1] ?? '').split(',').map((entry) => entry.trim());
  const names = entries.at(-1) === '' ? entries.slice(0, -1) : entries;
  if (names.length === 0 || !names.every((name) => PIT_MUTATOR.test(name))) {
    throw new Error(
      `No PIT mutators found in ${initScript}: list them as quoted names in def pitMutators`,
    );
  }
  return names.map((name) => name.slice(1, -1));
}

export const JAVA_BUILD_TOOLS = [MAVEN, GRADLE];

function presentBuildFiles(projectRoot: string): Set<string> {
  return new Set(
    ['pom.xml', MAVEN_WRAPPER, GRADLE_WRAPPER, ...GRADLE_BUILD_FILES].filter((name) =>
      existsSync(insideFolder(projectRoot, name, 'Build file')),
    ),
  );
}

export type JavaBuildDescription = {
  readonly tool: string;
  readonly both: boolean;
  readonly reason?: string;
};

export function describeJavaBuild(projectRoot: string): JavaBuildDescription {
  return describeBuildFiles(presentBuildFiles(projectRoot));
}

/** The build nitpicker picks from the names of the build files a project folder holds. */
export function describeBuildFiles(present: ReadonlySet<string>): JavaBuildDescription {
  const hasGradle = GRADLE_BUILD_FILES.some((name) => present.has(name));
  if (!present.has('pom.xml')) {
    return { tool: GRADLE, both: false };
  }
  if (!hasGradle) {
    return { tool: MAVEN, both: false };
  }
  if (present.has(MAVEN_WRAPPER) && !present.has(GRADLE_WRAPPER)) {
    return { tool: MAVEN, both: true, reason: 'mvnw exists and gradlew does not' };
  }
  const reason = present.has(GRADLE_WRAPPER)
    ? 'gradlew exists'
    : 'a Gradle build file exists and mvnw does not';
  return { tool: GRADLE, both: true, reason };
}

export function detectJavaBuild(projectRoot: string, configured?: string): string {
  return configured ?? describeJavaBuild(projectRoot).tool;
}
