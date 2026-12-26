import { describe, expect, it } from 'vitest';
import { callUntyped } from '../../values/boundaries/untyped-call.mts';
import { decodeOrKeepRawUri } from './uri.mts';

describe('decoding a report URI', () => {
  it('keeps a URI with a broken escape and passes on any other failure', () => {
    expect(decodeOrKeepRawUri('a%20b/100%.ts')).toBe('a%20b/100%.ts');
    expect(() => callUntyped(decodeOrKeepRawUri, Symbol('uri'))).toThrow(TypeError);
  });
});
