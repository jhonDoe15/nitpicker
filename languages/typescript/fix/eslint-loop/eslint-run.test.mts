import { describe, expect, it } from 'vitest';
import { eslintCheck, eslintPolicy } from './eslint-run.mts';

describe('eslintCheck', () => {
  it('finds the ESLint checks by name and refuses one that is not defined', () => {
    expect([eslintCheck('eslint-lint'), eslintPolicy.name]).toEqual([eslintPolicy, 'eslint-lint']);
    expect(() => eslintCheck('eslint-missing')).toThrow('The eslint-missing check is not defined');
  });
});
