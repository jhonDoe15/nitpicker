import { describe, expect, it } from 'vitest';
import { numbered } from './typed-jobs.mts';

describe('numbered', () => {
  it('puts the job number first in the JSON object', () => {
    expect(numbered('{"args":["a"]}', 7)).toBe('{"id":7,"args":["a"]}');
    expect(numbered(' { "args": [] } ', 1)).toBe('{"id":1,"args": [] }');
    expect(numbered('{}', 2)).toBe('{"id":2}');
    expect(JSON.parse(numbered('{ }', 3) ?? '')).toEqual({ id: 3 });
  });

  it('refuses a line that is not a JSON object', () => {
    expect(numbered('[1]', 1)).toBeUndefined();
    expect(numbered('', 1)).toBeUndefined();
  });
});
