import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { callModule, parseWithModule } from './parse-module.mts';

describe('parse modules', () => {
  it('calls a function the installed module exports', () => {
    expect(parseWithModule('yaml', 'id: a\n')).toEqual({ id: 'a' });
    expect(callModule('node:path', 'join', ['a', 'b'])).toBe(path.join('a', 'b'));
  });

  it('refuses a name the module does not export as a function', () => {
    expect(() => callModule('node:path', 'sep', [])).toThrow(
      new TypeError('node:path has no sep function'),
    );
  });
});
