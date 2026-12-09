import { describe, expect, it } from 'vitest';
import { parseJsonc, parsedJsonc } from './jsonc.mts';

describe('parsing JSON with comments', () => {
  it('drops line and block comments and trailing commas', () => {
    const text = '{\n  // a\n  "a": 1, /* b */ "b": [1, 2,],\n}\n';

    expect(parseJsonc(text)).toEqual({ a: 1, b: [1, 2] });
  });

  it('keeps comment markers and commas inside strings', () => {
    const text = '{ "url": "http://x/*y*/", "q": "a,]\\"//", }';

    expect(parseJsonc(text)).toEqual({ url: 'http://x/*y*/', q: 'a,]"//' });
  });

  it('reads plain JSON and a byte order mark', () => {
    expect(parseJsonc('﻿{"a": {"b": null}}')).toEqual({ a: { b: null } });
  });

  it('tolerates an unterminated comment', () => {
    expect(parseJsonc('{"a": 1} /* open')).toEqual({ a: 1 });
  });

  it('still rejects broken JSON', () => {
    expect(() => parseJsonc('{"a": }')).toThrow(SyntaxError);
  });
});

describe('parsing JSON with comments without throwing', () => {
  it('returns the value of valid text', () => {
    expect(parsedJsonc('{"a": 1, // note\n}')).toEqual({ kind: 'json', value: { a: 1 } });
  });

  it('returns the reason of broken text', () => {
    const parsed = parsedJsonc('{"a": }');

    expect(parsed.kind).toBe('malformed');
    expect('reason' in parsed && parsed.reason.startsWith('Unexpected token')).toBe(true);
  });
});
