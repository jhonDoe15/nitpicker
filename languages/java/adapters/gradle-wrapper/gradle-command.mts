import { existsSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { ancestorDirectories as untypedAncestorDirectories } from '../../../../shared/filesystem.mts';
import { explainedError } from '../../../../shared/messages/troubleshooting.mts';

const ancestorDirectories: (directory: string) => string[] = untypedAncestorDirectories;

type SpawnTarget = { readonly command: string; readonly args: string[]; readonly shell: boolean };
type GradleRequest = {
  readonly projectRoot: string;
  readonly configured: string | undefined;
  readonly args: readonly string[];
  readonly platform?: NodeJS.Platform | undefined;
  readonly environment?: Readonly<Record<string, string | undefined>> | undefined;
};
type TargetRequest = GradleRequest & {
  readonly wrapper: string;
  readonly windowsWrapper: string;
  readonly tool: string;
};

const EXECUTABLE_BITS = 0o111;
const WINDOWS_SCRIPT = /\.(?:bat|cmd)$/iu;
const SETTINGS_FILES = ['settings.gradle', 'settings.gradle.kts'];
const BUILD_ROOT_MARKERS = ['.git', '.mvn', ...SETTINGS_FILES];
const WRAPPER_PROPERTIES = path.join('gradle', 'wrapper', 'gradle-wrapper.properties');
const ISOLATED_PROJECTS = /^\s*(org\.gradle\.(?:unsafe\.)?isolated-projects)\s*[=:]\s*true\s*$/gmu;
const PINNED_GRADLE = /^distributionUrl=.*\/gradle-([\d.]+(?:-[\w.-]+)?)-(?:bin|all)\.zip\s*$/mu;

export function gradleTarget(options: GradleRequest): SpawnTarget {
  return wrapperTarget({
    ...options,
    args: [...isolatedProjectsOff(options.projectRoot, options.environment ?? {}), ...options.args],
    wrapper: 'gradlew',
    windowsWrapper: 'gradlew.bat',
    tool: 'gradle',
  });
}

function childPath(folder: string, name: string): string | undefined {
  const base = folder.endsWith(path.sep) ? folder : folder + path.sep;
  const full = path.resolve(folder, name);
  return full.startsWith(base) ? full : undefined;
}

function isFile(file: string | undefined): file is string {
  return file !== undefined && statSync(file, { throwIfNoEntry: false })?.isFile() === true;
}

function buildFolders(projectRoot: string): string[] {
  const folders = ancestorDirectories(path.resolve(projectRoot));
  const root = folders.findIndex((folder) =>
    BUILD_ROOT_MARKERS.some((marker) => {
      const file = childPath(folder, marker);
      return file !== undefined && existsSync(file);
    }),
  );
  return root === -1 ? folders : folders.slice(0, root + 1);
}

function nearestFile(projectRoot: string, name: string): string | undefined {
  return buildFolders(projectRoot)
    .map((folder) => childPath(folder, name))
    .find(isFile);
}

export function gradleWrapperScript(
  projectRoot: string,
  platform: NodeJS.Platform = process.platform,
): string | undefined {
  return nearestFile(projectRoot, platform === 'win32' ? 'gradlew.bat' : 'gradlew');
}

export function gradleBuildRoot(projectRoot: string): string {
  const withSettings = buildFolders(projectRoot).find((folder) =>
    SETTINGS_FILES.some((name) => isFile(childPath(folder, name))),
  );
  return withSettings ?? path.resolve(projectRoot);
}

function textIfFile(file: string | undefined): string {
  return isFile(file) ? readFileSync(file, 'utf8') : '';
}

export function gradlePropertiesTexts(
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>>,
): string[] {
  const userHome = environment['GRADLE_USER_HOME'] || path.join(homedir(), '.gradle');
  return [...buildFolders(projectRoot), path.resolve(userHome)].map((folder) =>
    textIfFile(childPath(folder, 'gradle.properties')),
  );
}

export function isolatedProjectsOff(
  projectRoot: string,
  environment: Readonly<Record<string, string | undefined>>,
): string[] {
  const properties = gradlePropertiesTexts(projectRoot, environment);
  const names = properties.flatMap((text) =>
    [...text.matchAll(ISOLATED_PROJECTS)].map((match) => match[1] ?? ''),
  );
  return [...new Set(names)]
    .toSorted((left, right) => left.localeCompare(right))
    .map((name) => `-D${name}=false`);
}

export function pinnedGradleVersion(projectRoot: string): string | undefined {
  const properties = nearestFile(projectRoot, WRAPPER_PROPERTIES);
  return properties === undefined
    ? undefined
    : PINNED_GRADLE.exec(readFileSync(properties, 'utf8'))?.[1];
}

export function wrapperTarget({
  projectRoot,
  configured,
  args,
  platform = process.platform,
  wrapper,
  windowsWrapper,
  tool,
}: TargetRequest): SpawnTarget {
  if (configured !== undefined && configured !== '') {
    return spawnTarget(configured, args);
  }
  if (platform === 'win32') {
    const script = nearestFile(projectRoot, windowsWrapper);
    return script === undefined
      ? { command: tool, args: args.map(quoted), shell: true }
      : spawnTarget(script, args);
  }
  const script = nearestFile(projectRoot, wrapper);
  if (script === undefined) {
    return { command: tool, args: [...args], shell: false };
  }
  assertUnixLineEndings(script, wrapper);
  return (statSync(script).mode & EXECUTABLE_BITS) === 0
    ? { command: 'sh', args: [script, ...args], shell: false }
    : { command: script, args: [...args], shell: false };
}

function assertUnixLineEndings(script: string, wrapper: string): void {
  const [firstLine = ''] = readFileSync(script, 'utf8').split('\n', 1);
  if (firstLine.endsWith('\r')) {
    throw explainedError(
      `${script} has Windows line endings (CRLF), so it cannot start. Convert it to LF and add ` +
        `"${wrapper} text eol=lf" to .gitattributes, so a checkout keeps it that way.`,
    );
  }
}

function spawnTarget(command: string, args: readonly string[]): SpawnTarget {
  if (!WINDOWS_SCRIPT.test(command)) {
    return { command, args: [...args], shell: false };
  }
  return { command: quoted(command), args: args.map(quoted), shell: true };
}

function quoted(word: string): string {
  return `"${word}"`;
}
