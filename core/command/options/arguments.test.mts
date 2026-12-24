import { describe, expect, it } from 'vitest';
import { parseArguments } from '../arguments.mts';

describe('parseArguments', () => {
  it('refuses another option as the value of an option', () => {
    expect(() => parseArguments(['--base', '--json'])).toThrow(
      new Error('--base requires a value'),
    );
  });
});
