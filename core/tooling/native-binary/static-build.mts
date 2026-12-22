import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { isText, textOf } from '../../../shared/values/readers.mts';
import { cachedValue } from '../../../shared/values/caching/cached-value.mts';
import { insideFolder } from '../../../shared/paths/contained-path.mts';

const FETCH_TIMEOUT_MS = 5 * 60 * 1000;
const EXECUTABLE_MODE = 0o755;
const fetches = new Map<string, { readonly file: string | undefined }>();

type Environment = Readonly<Record<string, string | undefined>>;

export type NativeBuild = {
  readonly name: string;
  readonly version: string;
  readonly executable: string;
};

function cacheRoot(environment: Environment): string {
  const roots = [
    environment['NITPICKER_NATIVE_CACHE'],
    path.join(homedir(), '.cache', 'nitpicker', 'native'),
  ];
  return textOf(roots.find((root) => isText(root) && root !== ''));
}

function unpacked(pack: string, folder: string): boolean {
  const extract = spawnSync('tar', ['-xzf', pack, '-C', folder, '--strip-components=1'], {
    encoding: 'utf8',
    timeout: FETCH_TIMEOUT_MS,
  });
  return extract.status === 0;
}

function npmPack(build: NativeBuild, work: string, npm: string): string | undefined {
  const pack = spawnSync(
    npm,
    [
      'pack',
      `${build.name}@${build.version}`,
      '--pack-destination',
      work,
      '--silent',
      '--ignore-scripts',
    ],
    { encoding: 'utf8', timeout: FETCH_TIMEOUT_MS },
  );
  return pack.status === 0 ? pack.stdout.trim().split('\n').pop() : undefined;
}

function unpackedBuild(build: NativeBuild, work: string, npm: string): string | undefined {
  const tarball = npmPack(build, work, npm);
  const folder = insideFolder(work, 'unpacked', 'unpack folder');
  mkdirSync(folder);
  if (tarball === undefined || !unpacked(insideFolder(work, tarball, 'tarball'), folder)) {
    return undefined;
  }
  chmodSync(insideFolder(folder, build.executable, 'executable'), EXECUTABLE_MODE);
  return folder;
}

function fetchInto(target: string, build: NativeBuild, npm: string): string | undefined {
  mkdirSync(path.dirname(target), { recursive: true });
  const work = mkdtempSync(`${target}.tmp-`);
  try {
    const folder = unpackedBuild(build, work, npm);
    if (folder === undefined) {
      return undefined;
    }
    renameSync(folder, target);
    return insideFolder(target, build.executable, 'native executable');
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

export function fetchedBuild(
  build: NativeBuild,
  environment: Environment = {},
): string | undefined {
  const target = insideFolder(
    cacheRoot(environment),
    `${build.name.replaceAll('/', '+')}@${build.version}`,
    'native build',
  );
  const file = insideFolder(target, build.executable, 'native executable');
  if (existsSync(file)) {
    return file;
  }
  const npm = textOf([environment['NITPICKER_NPM'], 'npm'].find(isText));
  return cachedValue(fetches, file, () => ({ file: fetchInto(target, build, npm) })).file;
}
