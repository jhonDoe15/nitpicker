import { describe, expect, it } from 'vitest';
import { parseArguments } from '../arguments.mts';

describe('parseArguments', () => {
  it('refuses another option as the value of an option', () => {
    expect(() => parseArguments(['--base', '--json'])).toThrow(
      new Error('--base requires a value'),
    );
  });

  it('refuses --metrics in a comparison, which always compares them', () => {
    expect(() => parseArguments(['--metrics'])).toThrow('--metrics only works with --all');
    expect(parseArguments(['--all', '--metrics']).metrics).toBe(true);
  });
});
