import { describe, expect, it } from 'vitest';
import type { Naming } from '../../plan/oxlint-shapes.mts';
import type { StageConfig } from '../../stage/oxlint-stage.mts';
import { lintConfigs } from '../stage-lint.mts';

const GIB = 1024 ** 3;
const naming: Naming = {
  ruleNames: new Map(),
  messageIdOf: () => undefined,
  ruleMessages: {},
  neutralized: new Map(),
};
const configs: StageConfig[] = [
  { configPath: 'plain.json', nativeConfigPath: 'n.json', files: ['a.ts'], typeAware: false },
  { configPath: 'typed.json', nativeConfigPath: 'n.json', files: ['a.ts'], typeAware: true },
];

function heldPlainPass({ typedFails }: { readonly typedFails: boolean }) {
  const events: string[] = [];
  const plain = Promise.withResolvers<undefined>();
  async function spawnReport(command: readonly string[]): Promise<unknown> {
    const kind = command.includes('--type-aware') ? 'typed' : 'plain';
    events.push(`start ${kind}`);
    if (kind === 'plain') {
      await plain.promise;
    } else if (typedFails) {
      throw new Error('typed failed');
    }
    events.push(`end ${kind}`);
    return { diagnostics: [] };
  }
  function releasePlain(): void {
    plain.resolve(undefined);
  }
  return { events, releasePlain, spawnReport };
}

async function outcomeOf(work: Promise<unknown>, events: string[]): Promise<string> {
  try {
    await work;
    return 'resolved';
  } catch (error) {
    return error instanceof Error ? error.message : 'not an error';
  } finally {
    events.push('settled');
  }
}

async function lintWithMemory(memory: number, typedFails: boolean) {
  const { events, releasePlain, spawnReport } = heldPlainPass({ typedFails });
  const outcome = outcomeOf(
    lintConfigs({
      stage: '.',
      naming,
      environment: {},
      timeoutMs: undefined,
      configs,
      memory,
      spawnReport,
    }),
    events,
  );
  await expect.poll(() => events.length > 0).toBe(true);
  return { events, releasePlain, outcome };
}

describe('the passes of one stage', () => {
  it('start the type-aware pass beside the plain one when memory allows', async () => {
    const { events, releasePlain, outcome } = await lintWithMemory(64 * GIB, false);
    await expect.poll(() => [...events]).toEqual(['start plain', 'start typed', 'end typed']);
    releasePlain();

    expect(await outcome).toBe('resolved');
    expect(events).toEqual(['start plain', 'start typed', 'end typed', 'end plain', 'settled']);
  });

  it('wait for the plain pass when memory is short', async () => {
    const { events, releasePlain, outcome } = await lintWithMemory(1, false);
    releasePlain();

    expect(await outcome).toBe('resolved');
    expect(events).toEqual(['start plain', 'end plain', 'start typed', 'end typed', 'settled']);
  });

  it('let the plain pass finish before reporting a type-aware failure', async () => {
    const { events, releasePlain, outcome } = await lintWithMemory(64 * GIB, true);
    await expect.poll(() => [...events]).toEqual(['start plain', 'start typed']);
    releasePlain();

    expect(await outcome).toBe('typed failed');
    expect(events).toEqual(['start plain', 'start typed', 'end plain', 'settled']);
  });
});
