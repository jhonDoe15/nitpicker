import { describe, expect, it } from '@jest/globals';
import { test as vitestTest } from 'vitest';

describe('imports', () => {
  it('imported it is a test', () => {});
  it('local it is not a test', () => {
    const it = (title: string, run: () => void) => run();
    it('helper', () => {});
    expect(1).toBe(1);
  });
  it('bench is not a test', () => {
    bench('speed', () => {});
    expect(1).toBe(1);
  });
  it('jest.fn is not expect', () => {
    const mock = jest.fn();
    mock();
  });
  vitestTest('imported from vitest is not a jest test', () => {});
});
