import { describe, expect, it } from 'vitest';
import { startMemoryBroker } from '../../../../diff/execution/memory/memory-broker.mts';
import type { RunContext } from '../project-rows.mts';
import { startRunServices } from './run-services.mts';

const ENVIRONMENT = { NITPICKER_ENGINE: 'off' };

function context(): RunContext {
  const cli = { environment: ENVIRONMENT, options: { fix: false } };
  return { cli } as unknown as RunContext;
}

describe('the services of a parallel run', () => {
  it.each([undefined, 'single' as const])('start and close with checks %s', async (checks) => {
    const broker = await startMemoryBroker(1024);
    const services = await startRunServices({ context: context(), broker, workers: 1, checks });
    expect(Object.keys(services.environment)).toContain('NITPICKER_PROJECT_CORES');
    await services.close();
    await broker.close();
  });
});
