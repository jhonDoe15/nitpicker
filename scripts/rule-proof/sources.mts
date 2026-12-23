import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  renameSync,
  rmSync,
  statSync,
} from 'node:fs';
import path from 'node:path';
import type { Case, Jar, Language, Proof } from './manifest.mts';

export type Checkout = {
  readonly dir: string;
  readonly files: readonly string[];
  readonly every: readonly string[];
  readonly jars: readonly string[];
  readonly base?: Checkout | undefined;
};
export type Version = 'commit' | 'patched' | 'fixed' | 'base';

const EXTENSIONS: Readonly<Record<Language, RegExp>> = {
  java: /\.java$/u,
  typescript: /\.[cm]?[jt]sx?$/u,
  rust: /\.rs$/u,
};

export function sha256(data: string | Uint8Array): string {
  return createHash('sha256').update(data).digest('hex');
}

function git(args: readonly string[], env: Readonly<Record<string, string>> = {}): void {
  execFileSync('git', [...args], {
    stdio: ['ignore', 'ignore', 'pipe'],
    env: { ...process.env, ...env },
  });
}

function fetched(cache: string, repo: string, commit: string): string {
  const gitDir = path.join(cache, 'git', sha256(repo).slice(0, 16));
  if (!existsSync(gitDir)) {
    git(['init', '--quiet', '--bare', gitDir]);
    git(['--git-dir', gitDir, 'remote', 'add', 'origin', repo]);
  }
  git([
    '--git-dir',
    gitDir,
    'fetch',
    '--quiet',
    '--depth',
    '1',
    '--filter=blob:none',
    'origin',
    commit,
  ]);
  return gitDir;
}

function jarPath(cache: string, jar: Jar): string {
  const file = path.join(cache, 'jars', `${jar.sha256}.jar`);
  if (!existsSync(file)) {
    mkdirSync(path.dirname(file), { recursive: true });
    const partial = `${file}.partial`;
    execFileSync('curl', ['-fsSL', '-o', partial, '--', jar.url], {
      stdio: ['ignore', 'ignore', 'pipe'],
    });
    const found = sha256(readFileSync(partial));
    if (found !== jar.sha256) {
      rmSync(partial);
      throw new Error(`${jar.url} has sha256 ${found}, not the pinned ${jar.sha256}`);
    }
    renameSync(partial, file);
  }
  return file;
}

function filesIn(dir: string): string[] {
  return readdirSync(dir, { recursive: true, encoding: 'utf8' })
    .map((file) => file.replaceAll('\\', '/'))
    .filter((file) => statSync(path.join(dir, file)).isFile())
    .toSorted();
}

function commitOf(one: Case, version: Version): string {
  if (version === 'fixed') {
    return one.fixed ?? one.commit;
  }
  return version === 'base' ? (one.base ?? one.commit) : one.commit;
}

function exists(gitDir: string, commit: string, file: string): boolean {
  const args = ['--git-dir', gitDir, 'ls-tree', '--name-only', commit, '--', file];
  return execFileSync('git', args, { encoding: 'utf8' }) !== '';
}

function unpack(gitDir: string, commit: string, files: readonly string[], cache: string): string {
  mkdirSync(path.join(cache, 'work'), { recursive: true });
  const dir = mkdtempSync(path.join(cache, 'work', 'case-'));
  if (files.length > 0) {
    const index = `${dir}.index`;
    const at = ['--git-dir', gitDir, '--work-tree', dir, '-c', 'core.symlinks=false'];
    git([...at, 'checkout', commit, '--', ...files], { GIT_INDEX_FILE: index });
    rmSync(index, { force: true });
  }
  return dir;
}

export function checkout(proof: Proof, one: Case, version: Version, cache: string): Checkout {
  const commit = commitOf(one, version);
  const gitDir = fetched(cache, one.repo, commit);
  const pinned = version === 'commit' || version === 'patched';
  const files = pinned ? one.files : one.files.filter((file) => exists(gitDir, commit, file));
  const dir = unpack(gitDir, commit, files, cache);
  if (version === 'patched' && one.patch !== undefined) {
    const patch = path.resolve(proof.folder, one.patch);
    execFileSync('git', ['apply', '--', patch], { cwd: dir, stdio: ['ignore', 'ignore', 'pipe'] });
  }
  const every = filesIn(dir);
  return {
    dir,
    files: every.filter((file) => EXTENSIONS[proof.language].test(file)),
    every,
    jars: one.classpath.map((jar) => jarPath(cache, jar)),
    base:
      one.base === undefined || version === 'base'
        ? undefined
        : checkout(proof, one, 'base', cache),
  };
}

export function remove(found: Checkout): void {
  rmSync(found.dir, { recursive: true, force: true });
  if (found.base !== undefined) {
    remove(found.base);
  }
}
