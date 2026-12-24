import { realpathSync } from 'node:fs';
import { readStandardInput } from '../../../shared/processes/standard-input.mts';
import { messageOf } from '../../../shared/values/readers.mts';

const MISSING_EXIT_CODE = 3;

type CacheHost = {
  readonly environment: NodeJS.ProcessEnv;
  readonly fetch: typeof fetch;
  readonly readInput: () => Promise<Buffer>;
  readonly stdout: { write(chunk: Buffer): unknown };
  readonly stderr: { write(text: string): unknown };
};

function requestHeaders(environment: NodeJS.ProcessEnv): Record<string, string> {
  const headers: Record<string, string> = { 'user-agent': 'nitpicker-findings-cache' };
  const rawHeader = environment['NITPICKER_CACHE_AUTH_HEADER_VALUE'];
  if (rawHeader !== undefined && rawHeader !== '') {
    const separator = rawHeader.indexOf(':');
    if (separator > 0) {
      headers[rawHeader.slice(0, separator).trim()] = rawHeader.slice(separator + 1).trim();
    }
  }
  return headers;
}

async function finishResponse(
  method: string,
  response: Response,
  stdout: CacheHost['stdout'],
): Promise<number> {
  if (method === 'GET' && (response.status === 404 || response.status === 403)) {
    return MISSING_EXIT_CODE;
  }
  if (!response.ok) {
    return 1;
  }
  if (method === 'GET') {
    stdout.write(Buffer.from(await response.arrayBuffer()));
  }
  return 0;
}

export async function requestCache(
  commandArguments: readonly string[],
  host: CacheHost,
): Promise<number> {
  const [method, url, timeoutText] = commandArguments;
  const headers = requestHeaders(host.environment);
  try {
    let body: string | undefined;
    if (method === 'PUT') {
      body = (await host.readInput()).toString('utf8');
      headers['content-type'] = 'application/json';
    }
    const response = await host.fetch(String(url), {
      method: String(method),
      headers,
      ...(body === undefined ? {} : { body }),
      redirect: 'follow',
      signal: AbortSignal.timeout(Number(timeoutText)),
    });
    return await finishResponse(String(method), response, host.stdout);
  } catch (error) {
    host.stderr.write(`${messageOf(error)}\n`);
    return 1;
  }
}

const invokedPath = process.argv[1];

if (invokedPath !== undefined && realpathSync(invokedPath) === import.meta.filename) {
  const status = await requestCache(process.argv.slice(2), {
    environment: process.env,
    fetch,
    readInput: readStandardInput,
    stdout: process.stdout,
    stderr: process.stderr,
  });
  if (status !== 0) {
    process.exit(status);
  }
}
