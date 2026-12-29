import { createHash } from 'node:crypto';
import { existsSync, globSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import path from 'node:path';
import { engineInputPatterns } from '../ci/engine-key/inputs.mts';

const LOCAL_INPUTS = [
  'engine/build.rs',
  'scripts/build-engine/**/*.mts',
  'scripts/ci/engine-key/inputs.mts',
];
const BUILD_VARIABLE =
  /^(?:CARGO_|RUST|CC(?:_|$)|CXX(?:_|$)|AR(?:_|$)|CFLAGS|CXXFLAGS|LDFLAGS|LD$)/u;

const NON_BUILD_VARIABLE =
  /^(?:CARGO_(?:BUILD_JOBS$|TARGET_DIR$|BUILD_TARGET(?:_DIR)?$|TERM_|HTTP_|NET_)|RUST_(?:BACKTRACE$|LOG$)|RUSTUP_(?!TOOLCHAIN$))/u;

export function engineBuildEnvironment(environment: NodeJS.ProcessEnv): NodeJS.ProcessEnv {
  return {
    ...environment,
    CARGO_PROFILE_RELEASE_LTO: 'false',
    CARGO_PROFILE_RELEASE_CODEGEN_UNITS: '16',
  };
}

function configFiles(root: string, environment: NodeJS.ProcessEnv): string[] {
  const directories: string[] = [];
  for (let directory = path.join(root, 'engine'); ; directory = path.dirname(directory)) {
    directories.push(path.join(directory, '.cargo'));
    if (path.dirname(directory) === directory) {
      break;
    }
  }
  directories.push(path.resolve(root, environment['CARGO_HOME'] ?? path.join(homedir(), '.cargo')));
  return directories.flatMap((directory) =>
    ['config', 'config.toml'].map((name) => path.join(directory, name)).filter(existsSync),
  );
}

export function engineInputFiles(root: string, environment: NodeJS.ProcessEnv): string[] {
  const matched = globSync([...engineInputPatterns(root), ...LOCAL_INPUTS], { cwd: root })
    .filter((file) => !file.endsWith('.test.mts') && statSync(path.join(root, file)).isFile())
    .map((file) => path.join(root, file));
  return [...new Set([...matched, ...configFiles(root, environment)])].sort();
}

export function engineKey(root: string, environment: NodeJS.ProcessEnv, compiler: string): string {
  const variables = Object.entries(engineBuildEnvironment(environment))
    .filter(([name]) => BUILD_VARIABLE.test(name) && !NON_BUILD_VARIABLE.test(name))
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
