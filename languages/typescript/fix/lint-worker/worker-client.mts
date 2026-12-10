import { spawn } from 'node:child_process';
import { existsSync, openSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { isInvokedModule } from '../../adapters/typed/static-checks.mts';
import {
  isAlive,
  pause,
  POLL_MS,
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

function startedWorker(directory: string, configPath: string): number | undefined {
  const running = workerPid(directory);
  if (running !== undefined && isAlive(running)) {
    return running;
  }
  const log = openSync(path.join(directory, 'worker.log'), 'a');
  const child = spawn(
    process.execPath,
    [workerScript, directory, configPath, String(process.ppid)],
    { cwd: process.cwd(), env: process.env, detached: true, stdio: ['ignore', log, log] },
  );
  child.on('error', () => undefined);
  child.unref();
  writeAtomically(workerPath(directory), { pid: child.pid });
  return child.pid;
}

function workerLog(directory: string): string {
  const file = path.join(directory, 'worker.log');
  return existsSync(file) ? readFileSync(file, 'utf8').slice(-LOG_TAIL) : '';
}

async function lint(directory: string, configPath: string, files: readonly string[]) {
  const pid = startedWorker(directory, configPath);
  const id = `${String(process.pid)}-${String(Date.now())}`;
  writeAtomically(requestPath(directory, id), { files });
  const reply = replyPath(directory, id);
  while (!existsSync(reply)) {
    if (pid === undefined || !isAlive(pid)) {
      return {
        status: 2,
        stdout: '',
        stderr: `The ESLint worker stopped.\n${workerLog(directory)}`,
      };
    }
    await pause(POLL_MS);
  }
  const answer = readReply(reply);
  rmSync(reply);
  return answer;
}

if (isInvokedModule(import.meta.url)) {
  const [directory = '', configPath = '', ...files] = process.argv.slice(2);
  const { status, stdout, stderr } = await lint(directory, configPath, files);
  process.stdout.write(stdout);
  process.stderr.write(stderr);
  process.exitCode = status;
}
