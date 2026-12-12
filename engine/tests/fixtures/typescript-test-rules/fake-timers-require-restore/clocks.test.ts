import { describe, it, expect, vi } from 'vitest';
import { jest } from '@jest/globals';
import sinon from 'sinon';
import { mock } from 'node:test';

describe('unrestored clocks', () => {
  it('vitest', () => {
    vi.useFakeTimers();
    expect(Date.now()).toBeGreaterThan(0);
  });

  it('jest', () => {
    jest.useFakeTimers();
  });

  it('node', () => {
    mock.timers.enable({ apis: ['setTimeout'] });
  });

  it('sinon', () => {
    const clock = sinon.useFakeTimers();
    clock.tick(10);
  });

  it('context clock is reset by the runner', (t) => {
    t.mock.timers.enable();
  });
});
