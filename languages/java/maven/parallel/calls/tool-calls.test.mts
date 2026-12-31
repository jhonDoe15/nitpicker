import { describe, expect, it } from 'vitest';
import { TOOL_RUN_CEILING_MS } from '../../../../../shared/processes/deadlines.mts';
import { toolRunsCeilingMs } from './tool-calls.mts';

describe('toolRunsCeilingMs', () => {
  it.each([
    [8, 4, 2],
    [9, 4, 3],
    [3, 0, 3],
  ])('gives %d tools on %d slots the ceiling of %d rounds', (tasks, limit, rounds) => {
    expect(toolRunsCeilingMs(tasks, limit)).toBe(rounds * TOOL_RUN_CEILING_MS);
  });
});
