import { spawnSync, type SpawnSyncReturns } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { isText, messageOf, textOf } from '../../../shared/values/readers.mts';
import { cachedValue } from '../../../shared/values/caching/cached-value.mts';
import { insideFolder } from '../../../shared/paths/contained-path.mts';
import { attempt } from '../../../shared/values/attempt/attempt.mts';
import { temporaryCacheFolder, writableFolder } from '../cache-folder/writable-folder.mts';
import { noteFailedDownload } from './replaced-tool-notice.mts';

const FETCH_TIMEOUT_MS = 5 * 60 * 1000;
const EXECUTABLE_MODE = 0o755;
const EXECUTABLE_LABEL = 'native executable';
const fetches = new Map<string, { readonly file: string | undefined }>();

type Environment = Readonly<Record<string, string | undefined>>;

export type NativeBuild = {
  readonly name: string;
  readonly version: string;
  readonly executable: string;
};

function preferredRoot(environment: Environment): string {
  const roots = [
    environment['NITPICKER_NATIVE_CACHE'],
    path.join(homedir(), '.cache', 'nitpicker', 'native'),
  ];
  return textOf(roots.find((root) => isText(root) && root !== ''));
}

function unpacked(pack: string, folder: string): void {
  const extract = spawnSync('tar', ['-xzf', pack, '-C', folder, '--strip-components=1'], {
    encoding: 'utf8',
    timeout: FETCH_TIMEOUT_MS,
  });
  if (extract.status !== 0) {
    throw new Error(failureOf('tar', extract));
  }
}

function failureOf(command: string, result: SpawnSyncReturns<string>): string {
  const stderr: unknown = result.stderr;
  const lines = isText(stderr) ? stderr.split('\n').filter((line) => line.trim() !== '') : [];
  const said = lines.find((line) => line.startsWith('npm error')) ?? lines[0];
  return `${command}: ${result.error?.message ?? said?.trim() ?? `status ${String(result.status)}`}`;
}

function packed(
  build: NativeBuild,
  { work, npm }: { readonly work: string; readonly npm: string },
  flags: readonly string[] = [],
): SpawnSyncReturns<string> {
  return spawnSync(
    npm,
    [
      'pack',
      `${build.name}@${build.version}`,
      '--pack-destination',
      work,
      '--loglevel=error',
      '--ignore-scripts',
      ...flags,
    ],
    { encoding: 'utf8', timeout: FETCH_TIMEOUT_MS },
  );
}

function npmPack(build: NativeBuild, work: string, npm: string): string {
  const first = packed(build, { work, npm });
  const pack =
    first.status === 0
      ? first
      : packed(build, { work, npm }, ['--cache', path.join(work, 'npm-cache')]);
  const tarball = pack.status === 0 ? pack.stdout.trim().split('\n').pop() : undefined;
  if (tarball === undefined) {
    throw new Error(failureOf('npm pack', pack));
  }
  return tarball;
}

function unpackedBuild(build: NativeBuild, work: string, npm: string): string {
  const tarball = npmPack(build, work, npm);
  const folder = insideFolder(work, 'unpacked', 'unpack folder');
  mkdirSync(folder);
  unpacked(insideFolder(work, tarball, 'tarball'), folder);
  chmodSync(insideFolder(folder, build.executable, 'executable'), EXECUTABLE_MODE);
  return folder;
}

function publish(folder: string, target: string, file: string): void {
  const renamed = attempt(() => {
    renameSync(folder, target);
  });
  if (!(renamed.ok || existsSync(file))) {
    throw renamed.error;
  }
}

function fetchInto(target: string, build: NativeBuild, npm: string): string {
  const file = insideFolder(target, build.executable, EXECUTABLE_LABEL);
  const work = mkdtempSync(`${target}.tmp-`);
  try {
    publish(unpackedBuild(build, work, npm), target, file);
    return file;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

function downloadedBuild(target: string, build: NativeBuild, npm: string): string | undefined {
  const fetched = attempt(() => fetchInto(target, build, npm));
  if (fetched.ok) {
    return fetched.value;
  }
  noteFailedDownload(`${build.name}@${build.version}`, messageOf(fetched.error));
  return undefined;
}

function buildFolder(root: string, build: NativeBuild): string {
  return insideFolder(root, `${build.name.replaceAll('/', '+')}@${build.version}`, 'native build');
}

export function fetchedBuild(
  build: NativeBuild,
  environment: Environment = {},
  fallback: string = temporaryCacheFolder(),
): string | undefined {
  const preferred = preferredRoot(environment);
  const cached = insideFolder(buildFolder(preferred, build), build.executable, EXECUTABLE_LABEL);
  if (existsSync(cached)) {
    return cached;
  }
  const root = writableFolder(preferred, { fallback });
  if (root === undefined) {
    noteFailedDownload(`${build.name}@${build.version}`, `${preferred} cannot be written`);
    return undefined;
  }
  const target = buildFolder(root, build);
  const file = insideFolder(target, build.executable, EXECUTABLE_LABEL);
  if (existsSync(file)) {
    return file;
  }
  const npm = textOf([environment['NITPICKER_NPM'], 'npm'].find(isText));
  return cachedValue(fetches, file, () => ({ file: downloadedBuild(target, build, npm) })).file;
}
