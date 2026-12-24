import { describe, expect, it } from 'vitest';
import { failureOf } from './failure-of.mts';

describe('failureOf', () => {
  it.each([
    ['what the command printed', { status: 1, stderr: 'no compiler\n' }, 'no compiler'],
    ['why it could not start', { error: { message: 'spawn java ENOENT' } }, 'spawn java ENOENT'],
    ['its status when it printed nothing', { status: 3 }, 'exit 3'],
    ['that a signal ended it', { status: null, stderr: '' }, 'exit null'],
    ['nothing more for a result without any of these', { status: 'gone' }, 'exit undefined'],
  ])('says %s', (_case, result, expected) => {
    expect(failureOf(result)).toBe(expected);
  });
});
