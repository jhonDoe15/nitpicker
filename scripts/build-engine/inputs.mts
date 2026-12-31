import { createHash } from 'node:crypto';
import { existsSync, globSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { engineInputPatterns } from '../ci/engine-key/inputs.mts';

const LOCAL_INPUTS = [
  'engine/build.rs',
  'scripts/build-engine/*.mts',
  'scripts/build-engine/command/*.mts',
  'scripts/ci/engine-key/inputs.mts',
];
const BUILD_VARIABLE =
  /^(?:CARGO_|RUST|CC(?:_|$)|CXX(?:_|$)|AR(?:_|$)|CFLAGS|CXXFLAGS|LDFLAGS|LD$)/u;

const NON_BUILD_VARIABLES: readonly RegExp[] = [
  /^CARGO_(?:BUILD_JOBS$|TARGET_DIR$|BUILD_TARGET(?:_DIR)?$|TERM_|HTTP_|NET_)/u,
  /^(?:RUST_(?:BACKTRACE$|LOG$)|RUSTUP_(?!TOOLCHAIN$))/u,
];

export function engineBuildEnvironment(environment: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  return {
    ...environment,
    CARGO_PROFILE_RELEASE_LTO: 'false',
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16',
  };
}

function withAncestors(directory: string): string[] {
  const depth = directory.split(path.sep).length;
  return Array.from({ length: depth }, (_, up) => path.resolve(directory, '../'.repeat(up)));
}

function configFiles(root: string, environment: NodeJS.ProcessEnv): string[] {
  const engine = path.resolve(root, 'engine');
  const directories = withAncestors(engine).map((directory) => path.resolve(directory, '.cargo'));
  directories.push(path.resolve(root, environment['CARGO_HOME'] ?? path.join(homedir(), '.cargo')));
  return directories.flatMap((directory) =>
    ['config', 'config.toml'].map((name) => path.join(directory, name)).filter(existsSync),
  );
}

function insideRoot(root: string, file: string): string {
  const full = path.resolve(root, file);
  if (!full.startsWith(path.resolve(root) + path.sep)) {
    throw new Error(`The engine input ${file} is outside ${root}`);
  }
  return full;
}

export function engineInputFiles(root: string, environment: NodeJS.ProcessEnv): string[] {
  const matched = globSync([...engineInputPatterns(root), ...LOCAL_INPUTS], { cwd: root })
    .filter((file) => !file.endsWith('.test.mts'))
    .map((file) => insideRoot(root, file))
    .filter((file) => statSync(file).isFile());
  return [...new Set([...matched, ...configFiles(root, environment)])].sort();
}

export function engineKey(root: string, environment: NodeJS.ProcessEnv, compiler: string): string {
  const variables = Object.entries(engineBuildEnvironment(environment))
    .filter(
      ([name]) =>
        BUILD_VARIABLE.test(name) && !NON_BUILD_VARIABLES.some((ignored) => ignored.test(name)),
    )
    .sort(([first], [second]) => first.localeCompare(second));
  const hash = createHash('sha256').update(
    JSON.stringify({ platform: process.platform, arch: process.arch, compiler, variables }),
  );
  for (const file of engineInputFiles(root, environment)) {
    const relative = path.relative(root, file);
    const name = relative.startsWith(`..${path.sep}`) ? file : relative;
    const content = createHash('sha256').update(readFileSync(file)).digest('hex');
    hash.update(JSON.stringify([name.replaceAll(path.sep, '/'), content]));
  }
  return hash.digest('hex');
}
