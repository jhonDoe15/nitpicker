import { describe, expect, it } from 'vitest';
import { requestCache } from '../http-cache-worker.mts';

const URL_OF_ENTRY = 'http://cache.invalid/key.json';
const TIMEOUT = '1000';

type Sent = { readonly url: Parameters<typeof fetch>[0]; readonly init: RequestInit | undefined };

async function send(
  method: string,
  {
    response = () => new Response('stored'),
    authHeader,
  }: { readonly response?: () => Response; readonly authHeader?: string } = {},
) {
  const sent: Sent[] = [];
  const written: string[] = [];
  const errors: string[] = [];
  const status = await requestCache([method, URL_OF_ENTRY, TIMEOUT], {
    environment: authHeader === undefined ? {} : { NITPICKER_CACHE_AUTH_HEADER_VALUE: authHeader },
    fetch: async (url, init) => {
      sent.push({ url, init });
      return response();
    },
    readInput: async () => Buffer.from('{"entry":1}'),
    stdout: { write: (chunk) => written.push(chunk.toString('utf8')) },
    stderr: { write: (text) => errors.push(text) },
  });
  return { status, sent, written, errors, headers: sent[0]?.init?.headers };
}

const AGENT = { 'user-agent': 'nitpicker-findings-cache' };

describe('findings cache worker', () => {
  it('writes the body of a found entry', async () => {
    const { status, written, sent } = await send('GET');

    expect({ status, written }).toEqual({ status: 0, written: ['stored'] });
    expect([sent[0]?.url, sent[0]?.init?.method, sent[0]?.init?.body]).toEqual([
      URL_OF_ENTRY,
      'GET',
      undefined,
    ]);
  });

  it('uploads standard input as JSON and writes nothing back', async () => {
    const { status, written, sent, headers } = await send('PUT');

    expect({ status, written }).toEqual({ status: 0, written: [] });
    expect(sent[0]?.init?.body).toBe('{"entry":1}');
    expect(headers).toEqual({ ...AGENT, 'content-type': 'application/json' });
  });

  it.each([
    ['GET', 404, 3],
    ['GET', 403, 3],
    ['GET', 500, 1],
    ['PUT', 404, 1],
  ])('exits for a %s answered with %i with status %i', async (method, answer, expected) => {
    const { status, written } = await send(method, {
      response: () => new Response('no', { status: answer }),
    });

    expect({ status, written }).toEqual({ status: expected, written: [] });
  });

  it.each([
    ['Authorization: Bearer a:b', { ...AGENT, Authorization: 'Bearer a:b' }],
    ['no separator', AGENT],
    [': value only', AGENT],
    ['', AGENT],
  ])('sends the authentication header %j when it names one', async (authHeader, expected) => {
    expect((await send('GET', { authHeader })).headers).toEqual(expected);
  });

  it('reports a request that could not be made', async () => {
    const { status, errors } = await send('GET', {
      response: () => {
        throw new TypeError('fetch failed');
      },
    });

    expect({ status, errors }).toEqual({ status: 1, errors: ['fetch failed\n'] });
  });
});
