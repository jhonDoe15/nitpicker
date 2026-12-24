import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';
import { checkoutModuleUrl } from '../../../../shared/paths/checkout-module.mts';
import { warnUnreachable } from './remote-access.mts';

const WORKER = fileURLToPath(
  checkoutModuleUrl(new URL('../http-cache-worker.mjs', import.meta.url)),
);
export const DEFAULT_TIMEOUT_MS = 5000;
const MAX_ENTRY_BYTES = 32 * 1024 * 1024;
const WORKER_START_GRACE_MS = 3000;
const CACHE_MISS_STATUS = 3;

type Remote = {
  readonly root: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly authHeader: string | undefined;
  readonly timeoutMs: number;
  broken: boolean;
};

type Reply = { readonly status: number; readonly stdout?: Buffer };

function request(
  remote: Remote,
  { method, key, input }: { method: string; key: string; input?: string },
): Reply {
  if (remote.broken) {
    return { status: 1 };
  }
  const result = spawnSync(
    process.execPath,
    [WORKER, method, `${remote.root}/${key}.json`, String(remote.timeoutMs)],
    {
      input,
      env: {
        ...remote.environment,
        NODE_USE_ENV_PROXY: '1',
        NITPICKER_CACHE_AUTH_HEADER_VALUE: remote.authHeader ?? '',
      },
      maxBuffer: MAX_ENTRY_BYTES,
      timeout: remote.timeoutMs + WORKER_START_GRACE_MS,
    },
  );
  const status = result.error === undefined && result.status !== null ? result.status : 1;
  if (status !== 0 && status !== CACHE_MISS_STATUS) {
    remote.broken = true;
    warnUnreachable(remote.root);
  }
  return { status, stdout: result.stdout };
}

export function createHttpStore({
  baseUrl,
  environment,
  authHeader,
  timeoutMs = DEFAULT_TIMEOUT_MS,
}: {
  readonly baseUrl: string;
  readonly environment: NodeJS.ProcessEnv;
  readonly authHeader?: string | undefined;
  readonly timeoutMs?: number;
}): {
  readonly get: (key: string) => string | undefined;
  readonly put: (key: string, text: string) => boolean;
} {
  const remote: Remote = {
    root: baseUrl.replace(/\/+$/u, ''),
    environment,
    authHeader,
    timeoutMs,
    broken: false,
  };
  return {
    get(key: string): string | undefined {
      const { status, stdout } = request(remote, { method: 'GET', key });
      return status === 0 ? stdout?.toString('utf8') : undefined;
    },
    put(key: string, text: string): boolean {
      return request(remote, { method: 'PUT', key, input: text }).status === 0;
    },
  };
}
