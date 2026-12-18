import { describe, expect, it } from 'vitest';
import { scratchTrees } from '../../../../shared/test-support/scratch-trees.mts';
import { memoryScaleOf } from './memory-scales.mts';
import { memoryEstimateMegabytes } from '../../../../core/diff/execution/preparation/project-size.mts';

const tree = scratchTrees('nitpicker-memory-scales-');

function projectWithTsconfig(): string {
  return tree({ 'tsconfig.json': '{}' });
}

function estimate(name: string, environment: Record<string, string>): number {
  return memoryEstimateMegabytes(
    { name, memoryScale: memoryScaleOf(name, environment) },
    projectWithTsconfig(),
    () => 0,
  );
}

const SERVED = { NITPICKER_TYPED_SERVER: '/tmp/nitpicker-ts-x/s' };

describe('memory scales', () => {
  it("counts no program for structure when the run's shared typed server holds it", () => {
    expect(estimate('structure', {})).toBe(3150);
    expect(estimate('structure', SERVED)).toBe(300);
    expect(estimate('structure', { NITPICKER_TYPED_SERVER: 'off' })).toBe(3150);
  });

  it('keeps the program of steps that open their own compiler', () => {
    expect(estimate('typescript-typecheck', SERVED)).toBe(2150);
    expect(estimate('eslint-lint', SERVED)).toBe(2150);
  });
});
