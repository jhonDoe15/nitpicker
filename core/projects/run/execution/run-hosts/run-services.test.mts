import { describe, expect, it } from 'vitest';
import { startMemoryBroker } from '../../../../diff/execution/memory/memory-broker.mts';
import { startRunServices } from './run-services.mts';

const ENVIRONMENT = { NITPICKER_ENGINE: 'off' };

const CLI = { environment: ENVIRONMENT, options: { fix: false } };

describe('the services of a parallel run', () => {
  it.each([undefined, 'single' as const])('start and close with checks %s', async (checks) => {
    const broker = await startMemoryBroker(1024);
    const services = await startRunServices({ cli: CLI, broker, workers: 1, checks });
    expect(Object.keys(services.environment)).toContain('NITPICKER_PROJECT_CORES');
    await services.close();
    await broker.close();
  });
});
