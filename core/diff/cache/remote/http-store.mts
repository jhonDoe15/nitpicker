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
  const root = baseUrl.replace(/\/+$/u, '');
  let broken = false;
  function request(
    method: string,
    key: string,
    input?: string,
  ): { readonly status: number; readonly stdout?: Buffer } {
    if (broken) {
      return { status: 1 };
    }
    const result = spawnSync(
      process.execPath,
      [WORKER, method, `${root}/${key}.json`, String(timeoutMs)],
      {
        input,
        env: {
          ...environment,
          NODE_USE_ENV_PROXY: '1',
          NITPICKER_CACHE_AUTH_HEADER_VALUE: authHeader ?? '',
        },
        maxBuffer: MAX_ENTRY_BYTES,
        timeout: timeoutMs + WORKER_START_GRACE_MS,
      },
    );
    const status = result.error === undefined && result.status !== null ? result.status : 1;
    if (status !== 0 && status !== CACHE_MISS_STATUS) {
      broken = true;
      warnUnreachable(root);
    }
    return { status, stdout: result.stdout };
  }
  return {
    get(key: string): string | undefined {
      const { status, stdout } = request('GET', key);
      return status === 0 ? stdout?.toString('utf8') : undefined;
    },
    put(key: string, text: string): boolean {
      return request('PUT', key, text).status === 0;
    },
  };
}
