import { afterEach, describe, expect, it, vi } from 'vitest';
import { warnUnreachable, workerEnvironment } from './remote-access.mts';

afterEach(() => {
  vi.restoreAllMocks();
});

describe('workerEnvironment', () => {
  it.each(['HTTPS_PROXY', 'https_proxy', 'HTTP_PROXY', 'http_proxy'])(
    'tells Node to use %s',
    (name) => {
      expect(workerEnvironment('a: b', { [name]: 'http://proxy:3128' })).toEqual({
        [name]: 'http://proxy:3128',
        NODE_USE_ENV_PROXY: '1',
        NITPICKER_CACHE_AUTH_HEADER_VALUE: 'a: b',
      });
    },
  );

  it('asks for no proxy without one', () => {
    expect(workerEnvironment(undefined, { HTTP_PROXY: '' })).toEqual({
      HTTP_PROXY: '',
      NITPICKER_CACHE_AUTH_HEADER_VALUE: '',
    });
  });
});

describe('warnUnreachable', () => {
  it('names the host and leaves out the rest of the address', () => {
    const warned = vi.spyOn(process, 'emitWarning').mockImplementation(() => undefined);

    warnUnreachable('https://user:secret@cache.example.com/nitpicker');
    warnUnreachable('not a url');

    expect(warned.mock.calls.map(([message]) => message)).toEqual([
      'the remote findings cache at cache.example.com could not be used, so this run goes on without it',
      'the remote findings cache at the configured address could not be used, so this run goes on without it',
    ]);
  });
});
