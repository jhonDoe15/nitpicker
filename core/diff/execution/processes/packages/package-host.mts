import { EventEmitter } from 'node:events';
import { truncateSync } from 'node:fs';
import path from 'node:path';
import {
  RUN_ALONE_STATUS,
  RUN_HOSTS_VARIABLE,
  sendHostRequest,
} from '../../../../../shared/processes/run-hosts/run-host-client.mts';
import { type HostedInvocation, type RunningTask, startHostedTask } from '../host-pool.mts';

export const SHARE_CHECKS = 'NITPICKER_SHARE_PACKAGE_CHECKS';

const SHARED_KINDS = new Set([
  'prettier',
  'typecheck',
  'coding-standards',
  'coupling',
  'test-runtime',
  'duplicates',
  'dead-code',
]);

const SHARED_SCRIPTS = new Set(['entry-points-runner.mjs', 'entry-points-runner.mts']);

function hasSharedKind(args: readonly string[]): boolean {
  const index = args.indexOf('--kind');
  return index >= 0 && SHARED_KINDS.has(args[index + 1] ?? '');
}

function isSharedCheck(script: string, args: readonly string[]): boolean {
  return SHARED_SCRIPTS.has(path.basename(script)) || hasSharedKind(args);
}

export function startPackageTask(invocation: HostedInvocation, stdoutFile: string): RunningTask {
  const address = invocation.env[RUN_HOSTS_VARIABLE];
  const [script = '', ...args] = invocation.args;
  if (
    invocation.env[SHARE_CHECKS] !== '1' ||
    !address ||
    address === 'off' ||
    invocation.command !== process.execPath ||
    !isSharedCheck(script, args)
  ) {
    return startHostedTask(invocation, stdoutFile);
  }
  const request = {
    packageCheck: true,
    script,
    args,
    cwd: invocation.cwd ?? process.cwd(),
    env: invocation.env,
    stdoutFile,
  };
  return sharedTask(address, JSON.stringify(request), () => {
    truncateSync(stdoutFile);
    return startHostedTask(invocation, stdoutFile);
  });
}

function sharedTask(address: string, line: string, fallback: () => RunningTask): RunningTask {
  const events = new EventEmitter();
  const stderr = new EventEmitter();
  let local: RunningTask | undefined;
  let stopped = false;
  const socket = sendHostRequest(address, line, (reply) => {
    if (stopped) {
      events.emit('close');
      return;
    }
    if (reply === undefined || reply.status === RUN_ALONE_STATUS) {
      try {
        local = fallback();
        local.stderr?.on('data', (chunk) => stderr.emit('data', chunk));
        local.events.once('error', (error: Error) => events.emit('error', error));
        local.events.once('close', (...args: unknown[]) => events.emit('close', ...args));
      } catch (error) {
        events.emit('error', error);
        events.emit('close');
      }
      return;
    }
    stderr.emit('data', Buffer.from(reply.stderr));
    events.emit('close', reply.status, reply.signal);
  });
  socket.on('error', () => undefined);
  return {
    events,
    stderr,
    signal(signal) {
      stopped = true;
      if (signal === 'SIGKILL' || socket.connecting) {
        socket.destroy();
      } else {
        socket.end();
      }
      local?.signal(signal);
    },
    release: () => local?.release(),
  };
}
