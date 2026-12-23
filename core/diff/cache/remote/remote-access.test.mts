import { afterEach, describe, expect, it, vi } from 'vitest';
import { warnUnreachable } from './remote-access.mts';

afterEach(() => {
  vi.restoreAllMocks();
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
