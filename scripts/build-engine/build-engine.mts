import { execFileSync, spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import {
  constants,
  copyFileSync,
  existsSync,
  mkdirSync,
  renameSync,
  rmSync,
  writeFileSync,
  readFileSync,
  utimesSync,
} from 'node:fs';
import path from 'node:path';
import { engineCandidates } from '../../shared/engine/engine-binary.mts';
import { withWaitedLock } from '../../core/tooling/file-lock.mts';
import { PROBE_TIMEOUT_MS, TOOL_RUN_CEILING_MS } from '../../shared/processes/deadlines.mts';
import { engineBuildEnvironment, engineInputFiles, engineKey } from './inputs.mts';

const [, RELEASE] = engineCandidates({
  root: '',
  platform: process.platform,
  arch: process.arch,
  exists: existsSync,
});
const NAME = path.basename(RELEASE);

export type CompileRequest = {
  readonly root: string;
  readonly targetDirectory: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly host: string;
};

type BuildOptions = {
  readonly build?: boolean;
  readonly environment?: NodeJS.ProcessEnv;
  readonly compiler?: (root: string, environment: NodeJS.ProcessEnv) => string;
  readonly compile?: (request: CompileRequest) => void;
};

export function engineCacheDirectory(root: string): string {
  const common = execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], {
    cwd: root,
    encoding: 'utf8',
    timeout: PROBE_TIMEOUT_MS,
  }).trim();
  return path.join(common, 'nitpicker-engine');
}

export function compilerIdentity(root: string, environment: NodeJS.ProcessEnv): string {
  const options = {
    cwd: path.join(root, 'engine'),
    env: environment,
    encoding: 'utf8' as const,
    timeout: PROBE_TIMEOUT_MS,
  };
  return [
    execFileSync(environment['RUSTC'] ?? 'rustc', ['-vV'], options),
    execFileSync('cargo', ['-V'], options),
  ].join('\n');
}

function runCargo(args: readonly string[], { root, environment }: CompileRequest): void {
  const { status, error, signal } = spawnSync('cargo', [...args], {
    cwd: path.join(root, 'engine'),
    env: environment,
    stdio: 'inherit',
    timeout: TOOL_RUN_CEILING_MS,
  });
  if (status !== 0) {
    throw new Error(`Engine build failed: ${error?.message ?? signal ?? String(status)}`);
  }
}

export function compileEngine(request: CompileRequest): void {
  const target = ['--target', request.host, '--target-dir', request.targetDirectory];
  runCargo(['clean', '--release', '-p', 'nitpicker-engine', ...target], request);
  runCargo(['build', '--release', '--locked', ...target], request);
}

function copyAtomically(source: string, destination: string): void {
  mkdirSync(path.dirname(destination), { recursive: true });
  const pending = `${destination}.${randomUUID()}.tmp`;
  try {
    copyFileSync(source, pending, constants.COPYFILE_FICLONE);
    renameSync(pending, destination);
  } finally {
    rmSync(pending, { force: true });
  }
}

function install(root: string, cached: string, environment: NodeJS.ProcessEnv): string {
  const destination = path.join(root, 'engine/target/release', NAME);
  const digest = (file: string) => createHash('sha256').update(readFileSync(file)).digest('hex');
  if (!existsSync(destination) || digest(destination) !== digest(cached)) {
    copyAtomically(cached, destination);
  }
  const now = new Date();
  utimesSync(destination, now, now);
  const inputs = engineInputFiles(root, environment).map((file) => file.replaceAll(' ', '\\ '));
  writeFileSync(`${destination.replace(/\.exe$/u, '')}.d`, `${destination}: ${inputs.join(' ')}\n`);
  return destination;
}

function hostOf(identity: string): string {
  const host = /^host: (\S+)$/mu.exec(identity)?.[1];
  if (host === undefined) {
    throw new Error('The Rust compiler did not report its host target');
  }
  return host;
}

export function prepareEngine(
  root: string,
  {
    build = true,
    environment = process.env,
    compiler = compilerIdentity,
    compile = compileEngine,
  }: BuildOptions = {},
): string | undefined {
  const cache = engineCacheDirectory(root);
  if (!build && !existsSync(cache)) {
    return undefined;
  }
  const effective = engineBuildEnvironment(environment);
  const identity = compiler(root, build ? effective : { ...effective, RUSTUP_AUTO_INSTALL: '0' });
  const host = hostOf(identity);
  const cachedFor = (key: string) => path.join(cache, 'binaries', key, NAME);
  const cached = cachedFor(engineKey(root, effective, identity));
  if (existsSync(cached)) {
    return install(root, cached, effective);
  }
  if (!build) {
    return undefined;
  }
  mkdirSync(cache, { recursive: true });
  return withWaitedLock(
    path.join(cache, 'build.lock'),
    { timeoutMs: TOOL_RUN_CEILING_MS, describe: 'Waiting for the shared engine build' },
    () => {
      const key = engineKey(root, effective, identity);
      const result = cachedFor(key);
      if (!existsSync(result)) {
        const targetDirectory = path.join(cache, 'target');
        compile({ root, targetDirectory, environment: effective, host });
        if (engineKey(root, effective, identity) !== key) {
          throw new Error('Engine inputs changed during the build; run npm run build:engine again');
        }
        copyAtomically(path.join(targetDirectory, host, 'release', NAME), result);
      }
      return install(root, result, effective);
    },
  );
}
