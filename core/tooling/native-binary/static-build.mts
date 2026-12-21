import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { cachedValue } from '../../../shared/values/caching/cached-value.mts';
import { insideFolder } from '../../../shared/paths/contained-path.mts';

const FETCH_TIMEOUT_MS = 5 * 60 * 1000;
const EXECUTABLE_MODE = 0o755;
const WINDOWS = process.platform === 'win32';
const fetches = new Map<string, { readonly file: string | undefined }>();

type Environment = Readonly<Record<string, string | undefined>>;

function cacheRoot(environment: Environment): string {
  const named = environment['NITPICKER_NATIVE_CACHE'];
  return named === undefined || named === ''
    ? path.join(homedir(), '.cache', 'nitpicker', 'native')
    : named;
}

function unpacked(pack: string, folder: string): boolean {
  const extract = spawnSync('tar', ['-xzf', pack, '-C', folder, '--strip-components=1'], {
    encoding: 'utf8',
    timeout: FETCH_TIMEOUT_MS,
  });
  return extract.status === 0;
}

function npmPack(name: string, version: string, work: string): string | undefined {
  const pack = spawnSync(
    'npm',
    ['pack', `${name}@${version}`, '--pack-destination', work, '--silent', '--ignore-scripts'],
    { encoding: 'utf8', timeout: FETCH_TIMEOUT_MS, shell: WINDOWS },
  );
  return pack.status === 0 ? pack.stdout.trim().split('\n').pop() : undefined;
}

function fetchInto(
  target: string,
  file: string,
  { name, version, executable }: { name: string; version: string; executable: string },
): string | undefined {
  mkdirSync(path.dirname(target), { recursive: true });
  const work = mkdtempSync(`${target}.tmp-`);
  try {
    const tarball = npmPack(name, version, work);
    const folder = insideFolder(work, 'unpacked', 'unpack folder');
    mkdirSync(folder);
    if (tarball === undefined || !unpacked(insideFolder(work, tarball, 'tarball'), folder)) {
      return undefined;
    }
    chmodSync(insideFolder(folder, executable, 'executable'), EXECUTABLE_MODE);
    renameSync(folder, target);
    return file;
  } catch (error: unknown) {
    if (existsSync(file)) {
      return file;
    }
    process.emitWarning(`fetching ${name}@${version} failed: ${String(error)}`);
    return undefined;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}

export function fetchedBuild(
  name: string,
  version: string,
  executable: string,
  environment: Environment = {},
): string | undefined {
  const target = insideFolder(
    cacheRoot(environment),
    `${name.replaceAll('/', '+')}@${version}`,
    'native build',
  );
  const file = insideFolder(target, executable, 'native executable');
  if (existsSync(file)) {
    return file;
  }
  return cachedValue(fetches, file, () => ({
    file: fetchInto(target, file, { name, version, executable }),
  })).file;
}
