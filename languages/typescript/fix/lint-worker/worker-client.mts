import { spawn } from 'node:child_process';
import { closeSync, existsSync, openSync, readFileSync } from 'node:fs';
import { rm } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../shared/processes/environment.mts';
import { isInvokedModule } from '../../adapters/typed/static-checks.mts';
import {
  exists,
  isAlive,
  type LintReply,
  pollUntil,
  readReply,
  replyPath,
  requestPath,
  workerPath,
  workerPid,
  writeAtomically,
} from './worker-files.mts';

const LOG_TAIL = 4000;

const workerScript = fileURLToPath(
  checkoutModuleUrl(new URL('./lint-worker.mjs', import.meta.url)),
);

function startedWorker(pass: WorkerPass): number | undefined {
  const running = workerPid(pass.directory);
  if (running !== undefined && isAlive(running)) {
    return running;
  }
  const log = openSync(path.join(pass.directory, 'worker.log'), 'a');
  try {
    return spawnedWorker(pass, log);
  } finally {
    closeSync(log);
  }
}

function spawnedWorker(
  { directory, configPath, cwd, owner, environment }: WorkerPass,
  log: number,
): number | undefined {
  const child = spawn(process.execPath, [workerScript, directory, configPath, String(owner)], {
    cwd,
    env: environment,
    detached: true,
    stdio: ['ignore', log, log],
  });
  child.on('error', () => undefined);
  child.unref();
  writeAtomically(workerPath(directory), { pid: child.pid });
  return child.pid;
}

function workerLog(directory: string): string {
  const file = path.join(directory, 'worker.log');
  return existsSync(file) ? readFileSync(file, 'utf8').slice(-LOG_TAIL) : '';
}

export type WorkerPass = {
  readonly directory: string;
  readonly configPath: string;
  readonly files: readonly string[];
  readonly cwd: string;
  readonly owner: number;
  readonly environment: Environment | undefined;
};

async function answerOf(reply: string, pid: number | undefined, directory: string) {
  if (await exists(reply)) {
    const answer = readReply(reply);
    await rm(reply);
    return answer;
  }
  if (pid === undefined || !isAlive(pid)) {
    return { status: 2, stdout: '', stderr: `The ESLint worker stopped.\n${workerLog(directory)}` };
  }
  return undefined;
}

export function lintThroughWorker(pass: WorkerPass): Promise<LintReply> {
  const { directory, files } = pass;
  const pid = startedWorker(pass);
  const id = `${String(pass.owner)}-${String(Date.now())}`;
  writeAtomically(requestPath(directory, id), { files });
  const reply = replyPath(directory, id);
  return pollUntil(() => answerOf(reply, pid, directory));
}

function commandLinePass(argv: readonly string[]): WorkerPass {
  const [directory = '', configPath = '', separator = '', ...files] = argv;
  return {
    directory,
    configPath,
    files: separator === '--' ? files : [separator, ...files],
    cwd: process.cwd(),
    owner: process.ppid,
    environment: undefined,
  };
}

if (isInvokedModule(import.meta.url)) {
  const { status, stdout, stderr } = await lintThroughWorker(
    commandLinePass(process.argv.slice(2)),
  );
  process.stdout.write(stdout);
  process.stderr.write(stderr);
  process.exitCode = status;
}
