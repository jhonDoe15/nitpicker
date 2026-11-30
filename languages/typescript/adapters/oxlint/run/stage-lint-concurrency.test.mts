import { describe, expect, it, vi } from 'vitest';
import type { Naming } from '../plan/oxlint-shapes.mts';
import type { StageConfig } from '../stage/oxlint-stage.mts';
import { lintConfigs } from './stage-lint.mts';

const events: string[] = [];
let release: (() => void) | undefined;
let failTypeAware = false;

vi.mock('../oxlint-process.mts', () => ({
  oxlintBinary: () => 'oxlint',
  tsgolintBinary: () => 'tsgolint',
  spawnJsonAsync: vi.fn(async (command: string[]) => {
    const kind = command.includes('--type-aware') ? 'typed' : 'plain';
    events.push(`start ${kind}`);
    if (kind === 'plain') {
      await new Promise<void>((resolve) => {
        release = resolve;
      });
    } else if (failTypeAware) {
      throw new Error('typed failed');
    }
    events.push(`end ${kind}`);
    return { diagnostics: [] };
  }),
}));

const GIB = 1024 ** 3;
const naming = {} as Naming;
const configs: StageConfig[] = [
  { configPath: 'plain.json', nativeConfigPath: 'n.json', files: ['a.ts'], typeAware: false },
  { configPath: 'typed.json', nativeConfigPath: 'n.json', files: ['a.ts'], typeAware: true },
];
const run = { stage: '.', naming, environment: {}, timeoutMs: undefined, configs };

async function startedBeforePlainEnds(memory: number): Promise<string[]> {
  events.length = 0;
  const done = lintConfigs({ ...run, memory });
  await new Promise((resolve) => setTimeout(resolve, 20));
  const seen = [...events];
  release?.();
  await done;
  return seen;
}

describe('the passes of one stage', () => {
  it('start the type-aware pass beside the plain one when memory allows', async () => {
    expect(await startedBeforePlainEnds(64 * GIB)).toEqual([
      'start plain',
      'start typed',
      'end typed',
    ]);
  });

  it('wait for the plain pass when memory is short', async () => {
    expect(await startedBeforePlainEnds(1)).toEqual(['start plain']);
  });

  it('let the plain pass finish before reporting a type-aware failure', async () => {
    failTypeAware = true;
    events.length = 0;
    const outcome = lintConfigs({ ...run, memory: 64 * GIB }).then(
      () => 'resolved',
      (error: Error) => error.message,
    );
    await new Promise((resolve) => setTimeout(resolve, 20));
    release?.();
    expect(await outcome).toBe('typed failed');
    expect(events).toContain('end plain');
    failTypeAware = false;
  });
});
