import { describe, expect, it, vi } from 'vitest';
import { runModuleChecks } from '../parallel/module-tasks.mts';

const calls = vi.hoisted(() => ({
  guards: 0,
  effects: [] as unknown[],
  architecture: [] as unknown[],
}));

vi.mock('../guards/maven-guards.mts', () => ({
  runGuards: () => {
    calls.guards += 1;
  },
}));
vi.mock('./maven-effects.mts', () => ({
  runEffects: (options: unknown) => calls.effects.push(options),
}));
vi.mock('../spring/maven-spring-arch.mts', () => ({
  runSpringArch: (options: unknown) => calls.architecture.push(options),
}));
vi.mock('../quick/maven-test-phase.mts', () => ({ runCoverageTools: () => undefined }));

describe('runModuleChecks', () => {
  it('runs the effects rules of a module with the effects options unless the engine ran them', () => {
    const options = { effectsOptions: ['a=1'], coverageModule: 'm', project: {} };

    runModuleChecks({ ...options, effectsOnEngine: true });
    expect([calls.guards, calls.effects, calls.architecture.length]).toEqual([1, [], 1]);

    runModuleChecks({ ...options, effectsOnEngine: false });
    expect([calls.guards, calls.effects, calls.architecture.length]).toEqual([
      2,
      [{ ...options, effectsOnEngine: false, options: ['a=1'] }],
      2,
    ]);
  });
});
