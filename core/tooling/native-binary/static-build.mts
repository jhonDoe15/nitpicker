import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, renameSync, rmSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';

const FETCH_TIMEOUT_MS = 5 * 60 * 1000;

function cacheRoot(environment: Readonly<Record<string, string | undefined>>): string {
  const named = environment['NITPICKER_NATIVE_CACHE'];
  return named === undefined || named === ''
    ? path.join(homedir(), '.cache', 'nitpicker', 'native')
    : named;
}

function unpacked(pack: string, folder: string): boolean {
  const extract = spawnSync('tar', ['-xzf', pack, '-C', folder, '--strip-components=1'], {
    encoding: 'utf8',
  });
  return extract.status === 0;
}

export function fetchedBuild(
  name: string,
  version: string,
  executable: string,
  environment: Readonly<Record<string, string | undefined>> = process.env,
): string | undefined {
  const target = path.join(cacheRoot(environment), `${name.replaceAll('/', '+')}@${version}`);
  const file = path.join(target, executable);
  if (existsSync(file)) {
    return file;
  }
  mkdirSync(path.dirname(target), { recursive: true });
  const work = mkdtempSync(`${target}.tmp-`);
  try {
    const pack = spawnSync(
      'npm',
      ['pack', `${name}@${version}`, '--pack-destination', work, '--silent', '--ignore-scripts'],
      { encoding: 'utf8', timeout: FETCH_TIMEOUT_MS, shell: process.platform === 'win32' },
    );
    const tarball = pack.status === 0 ? pack.stdout.trim().split('\n').pop() : undefined;
    const folder = path.join(work, 'unpacked');
    mkdirSync(folder);
    if (tarball === undefined || !unpacked(path.join(work, tarball), folder)) {
      return undefined;
    }
    chmodSync(path.join(folder, executable), 0o755);
    renameSync(folder, target);
    return file;
  } catch {
    return existsSync(file) ? file : undefined;
  } finally {
    rmSync(work, { recursive: true, force: true });
  }
}
