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
import { insideFolder } from '../../shared/paths/contained-path.mts';
import { GIT_OUTPUT_LIMIT_BYTES, GIT_TIMEOUT_MS } from '../../shared/processes/deadlines.mts';
import { packageFolder, writeTypedProject } from './types/typed-project.mts';
import { type Case, type Jar, type Language, type Proof } from './manifest.mts';

export type Store = { readonly cache: string; readonly environment: Readonly<NodeJS.ProcessEnv> };

export type Checkout = {
  readonly dir: string;
  readonly files: readonly string[];
  readonly every: readonly string[];
  readonly jars: readonly string[];
  readonly runtimeJars: readonly string[];
  readonly project?: string | undefined;
  readonly base?: Checkout | undefined;
};

export type Version = 'commit' | 'patched' | 'fixed' | 'base';
export type Wanted = { readonly proof: Proof; readonly one: Case; readonly version: Version };

type Pinned = { readonly gitDir: string; readonly commit: string };

const EXTENSIONS: Readonly<Record<Language, RegExp>> = {
  java: /\.java$/u,
  typescript: /\.[cm]?[jt]sx?$/u,
  rust: /\.rs$/u,
};
const CACHE_NAME_LENGTH = 16;
const CACHED_FILE = 'cached file';
const BASE_PREFIX = 'base/';
const GIT_DIR = '--git-dir';
const QUIET = '--quiet';

export function sha256(data: string | Uint8Array): string {
  return createHash('sha256').update(data).digest('hex');
}

function run(
  command: string,
  args: readonly string[],
  environment: Readonly<NodeJS.ProcessEnv>,
): string {
  return execFileSync(command, [...args], {
    encoding: 'utf8',
    env: environment,
    maxBuffer: GIT_OUTPUT_LIMIT_BYTES,
    stdio: ['ignore', 'pipe', 'pipe'],
    timeout: GIT_TIMEOUT_MS,
  });
}

function fetched(store: Store, repo: string, commit: string): Pinned {
  const gitDir = insideFolder(
    path.resolve(store.cache, 'git'),
    sha256(repo).slice(0, CACHE_NAME_LENGTH),
    CACHED_FILE,
  );
  function git(...args: string[]): string {
    return run('git', args, store.environment);
  }
  if (!existsSync(gitDir)) {
    git('init', QUIET, '--bare', gitDir);
    git(GIT_DIR, gitDir, 'remote', 'add', 'origin', repo);
  }
  git(GIT_DIR, gitDir, 'fetch', QUIET, '--depth', '1', '--filter=blob:none', 'origin', commit);
  return { gitDir, commit };
}

function jarPath(store: Store, jar: Jar, extension = 'jar'): string {
  const folder = path.resolve(store.cache, 'jars');
  const file = insideFolder(folder, `${jar.sha256}.${extension}`, CACHED_FILE);
  if (!existsSync(file)) {
    mkdirSync(folder, { recursive: true });
    const partial = insideFolder(folder, `${jar.sha256}.partial`, CACHED_FILE);
    run(
      'curl',
      ['-fsSL', '--retry', '6', '--retry-delay', '10', '-o', partial, '--', jar.url],
      store.environment,
    );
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
    .filter((file) => statSync(insideFolder(dir, file, CACHED_FILE)).isFile())
    .toSorted();
}

function commitOf(one: Case, version: Version): string {
  switch (version) {
    case 'fixed':
      return one.fixed ?? one.commit;
    case 'base':
      return one.base ?? one.commit;
    case 'commit':
    case 'patched':
      return one.commit;
  }
}

function listedFiles(store: Store, pinned: Pinned, { one, version }: Wanted): readonly string[] {
  if (version === 'commit' || version === 'patched') {
    return one.files;
  }
  const tree = [GIT_DIR, pinned.gitDir, 'ls-tree', '--name-only', pinned.commit, '--'];
  return one.files.filter((file) => run('git', [...tree, file], store.environment) !== '');
}

function unpack(store: Store, pinned: Pinned, files: readonly string[]): string {
  const work = path.resolve(store.cache, 'work');
  mkdirSync(work, { recursive: true });
  const dir = mkdtempSync(`${work}${path.sep}case-`);
  if (files.length > 0) {
    const index = `${dir}.index`;
    const at = [GIT_DIR, pinned.gitDir, '--work-tree', dir, '-c', 'core.symlinks=false'];
    run('git', [...at, 'checkout', pinned.commit, '--', ...files], {
      ...store.environment,
      GIT_INDEX_FILE: index,
    });
    rmSync(index, { force: true });
  }
  return dir;
}

function runtimeOf(one: Case, version: Version): readonly Jar[] {
  return version === 'fixed' && one.fixedRuntimeClasspath.length > 0
    ? one.fixedRuntimeClasspath
    : one.runtimeClasspath;
}

function typedProject(
  store: Store,
  { proof, one }: Wanted,
  { dir, files }: { readonly dir: string; readonly files: readonly string[] },
) {
  if (!proof.types) {
    return undefined;
  }
  for (const entry of one.packages) {
    const archive = jarPath(store, entry, 'tgz');
    const target = packageFolder(dir, entry.name);
    run('tar', ['-xzf', archive, '--strip-components=1', '-C', target], store.environment);
  }
  return writeTypedProject(dir, one, files);
}

function single(store: Store, wanted: Wanted): Checkout {
  const { proof, one, version } = wanted;
  const pinned = fetched(store, one.repo, commitOf(one, version));
  const dir = unpack(store, pinned, listedFiles(store, pinned, wanted));
  if (version === 'patched' && one.patch !== undefined) {
    const patch = insideFolder(proof.folder, one.patch, CACHED_FILE);
    execFileSync('git', ['apply', '--', patch], {
      cwd: dir,
      env: store.environment,
      stdio: 'ignore',
      timeout: GIT_TIMEOUT_MS,
    });
  }
  const every = filesIn(dir);
  const files = every.filter((file) => EXTENSIONS[proof.language].test(file));
  return {
    dir,
    files,
    every,
    project: typedProject(store, wanted, { dir, files }),
    jars: one.classpath.map((jar) => jarPath(store, jar)),
    runtimeJars: runtimeOf(one, version).map((jar) => jarPath(store, jar)),
  };
}

export function checkout(store: Store, wanted: Wanted): Checkout {
  const found = single(store, wanted);
  return wanted.one.base === undefined
    ? found
    : { ...found, base: single(store, { ...wanted, version: 'base' }) };
}

export function lineReader(found: Checkout): (file: string, line: number) => string {
  const lines = new Map<string, string[]>();
  function source(file: string): string {
    return file.startsWith(BASE_PREFIX) && found.base !== undefined
      ? insideFolder(found.base.dir, file.slice(BASE_PREFIX.length), CACHED_FILE)
      : insideFolder(found.dir, file, CACHED_FILE);
  }
  return function lineOf(file, line) {
    const text = lines.get(file) ?? readFileSync(source(file), 'utf8').split(/\r\n|\r|\n/u);
    lines.set(file, text);
    return text[line - 1] ?? '';
  };
}

export function remove(found: Checkout): void {
  for (const dir of [found.dir, found.base?.dir]) {
    if (dir !== undefined) {
      rmSync(dir, { recursive: true, force: true });
    }
  }
}
