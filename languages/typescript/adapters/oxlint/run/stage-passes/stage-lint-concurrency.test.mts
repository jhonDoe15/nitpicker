import { totalmem } from 'node:os';
import { describe, expect, it } from 'vitest';
import type { Naming } from '../../plan/oxlint-shapes.mts';
import type { StageConfig } from '../../stage/oxlint-stage.mts';
import { lintConfigs, settledBeside, sliceCount } from '../stage-lint.mts';
import { leasedFanOut } from '../../../../../../shared/processes/memory/leased-fan-out.mts';

const GIB = 1024 ** 3;
const naming: Naming = {
  ruleNames: new Map(),
  messageIdOf: () => undefined,
  ruleMessages: {},
  neutralized: new Map(),
};
const stageFiles = {
  nativeConfigPath: 'n.json',
  files: ['a.ts'],
  loadsPlugins: false,
  ruleSets: new Map(),
};
const configs: StageConfig[] = [
  { ...stageFiles, configPath: 'plain.json', typeAware: false },
  { ...stageFiles, configPath: 'typed.json', typeAware: true },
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
      unfilteredKeys: true,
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
    await expect.poll(() => [...events]).toEqual(['start typed', 'end typed', 'start plain']);
    releasePlain();

    expect(await outcome).toBe('resolved');
    expect(events).toEqual(['start typed', 'end typed', 'start plain', 'end plain', 'settled']);
  });

  it('wait for the plain pass when memory is short', async () => {
    const { events, releasePlain, outcome } = await lintWithMemory(1, false);
    releasePlain();

    expect(await outcome).toBe('resolved');
    expect(events).toEqual(['start plain', 'end plain', 'start typed', 'end typed', 'settled']);
  });

  it('start the type-aware pass first and lease memory for the plain one beside it', async () => {
    const { events, releasePlain, spawnReport } = heldPlainPass({ typedFails: false });
    const typedHeld = Promise.withResolvers<undefined>();
    const grant = Promise.withResolvers<() => void>();
    const asked: number[] = [];
    const ledger = {
      acquire: (megabytes: number) => {
        asked.push(megabytes);
        return grant.promise;
      },
    };
    const outcome = outcomeOf(
      lintConfigs({
        stage: '.',
        naming,
        environment: {},
        timeoutMs: undefined,
        unfilteredKeys: true,
        configs,
        memory: 64 * GIB,
        spawnReport: async (command) => {
          if (command.includes('--type-aware')) {
            events.push('typed waits');
            await typedHeld.promise;
          }
          return spawnReport(command);
        },
        fanOut: leasedFanOut(ledger, 1536),
      }),
      events,
    );
    await expect.poll(() => [...events]).toEqual(['typed waits']);
    expect(asked).toEqual([1536]);

    grant.resolve(() => undefined);
    await expect.poll(() => [...events]).toEqual(['typed waits', 'start plain']);
    typedHeld.resolve(undefined);
    releasePlain();

    expect(await outcome).toBe('resolved');
  });

  it('let the plain pass finish before reporting a type-aware failure', async () => {
    const { events, releasePlain, outcome } = await lintWithMemory(64 * GIB, true);
    await expect.poll(() => [...events]).toEqual(['start typed', 'start plain']);
    releasePlain();

    expect(await outcome).toBe('typed failed');
    expect(events).toEqual(['start typed', 'start plain', 'end plain', 'settled']);
  });
});

describe('the argument chunks of a plain pass', () => {
  async function commandsFor(files: readonly string[]): Promise<string[][]> {
    const commands: string[][] = [];
    const config = {
      configPath: 'plain.json',
      nativeConfigPath: 'n.json',
      files,
      typeAware: false,
      loadsPlugins: false,
      ruleSets: new Map(),
    };
    await lintConfigs({
      stage: '.',
      naming,
      environment: {},
      timeoutMs: undefined,
      unfilteredKeys: true,
      configs: [config],
      spawnReport: (command) => {
        commands.push(command.filter((argument) => argument.endsWith('.ts')));
        return Promise.resolve({ diagnostics: [] });
      },
    });
    return commands;
  }

  const long = (letter: string) => `${letter.repeat(600_000)}.ts`;

  it('start a new command when the files no longer fit in one', async () => {
    expect(await commandsFor([long('a'), long('b'), 'c.ts'])).toEqual([
      [long('a')],
      [long('b'), 'c.ts'],
    ]);
  });

  it('count the bytes of a name, not its characters', async () => {
    const wide = (letter: string) => `${letter.repeat(200_000)}.ts`;

    expect(await commandsFor([wide('\u3042'), wide('\u3044')])).toEqual([
      [wide('\u3042')],
      [wide('\u3044')],
    ]);
  });

  it('keep a file longer than the limit in a command of its own', async () => {
    const huge = `${'h'.repeat(1_100_000)}.ts`;

    expect(await commandsFor([huge, 'a.ts'])).toEqual([[huge], ['a.ts']]);
  });

  it('run nothing when there is no file', async () => {
    expect(await commandsFor([])).toEqual([]);
  });
});

describe('the processes of a plain pass', () => {
  async function processesFor(loadsPlugins: boolean): Promise<number> {
    let processes = 0;
    const files = Array.from({ length: 1000 }, (_file, index) => `${String(index)}.ts`);
    await lintConfigs({
      stage: '.',
      naming,
      environment: {},
      timeoutMs: undefined,
      unfilteredKeys: true,
      configs: [{ ...stageFiles, configPath: 'plain.json', files, typeAware: false, loadsPlugins }],
      spawnReport: () => {
        processes += 1;
        return Promise.resolve({ diagnostics: [] });
      },
    });
    return processes;
  }

  it('are several only for plugins, since oxlint runs its own rules on every CPU', async () => {
    expect(await processesFor(false)).toBe(1);
    expect(await processesFor(true)).toBe(sliceCount(1000));
  });
});

describe('the lint beside the residual pass', () => {
  const crowd = [
    {
      configPath: 'plain.json',
      nativeConfigPath: 'n.json',
      files: Array.from(
        { length: Math.ceil(totalmem() / 1024 ** 2) },
        (_file, index) => `${String(index)}.ts`,
      ),
      typeAware: true,
      loadsPlugins: false,
      ruleSets: new Map(),
    },
  ];
  const lint = () => Promise.resolve([{ filePath: 'a.ts', messages: [] }]);
  const residual = () => Promise.resolve([{ filePath: 'b.ts', messages: [] }]);

  it('runs the residual pass after the lint pass when the files do not fit beside it', async () => {
    const order: string[] = [];
    const settled = await settledBeside(
      () => {
        order.push('lint');
        return lint();
      },
      () => {
        order.push('residual');
        return residual();
      },
      { configs: crowd },
    );

    expect(order).toEqual(['lint', 'residual']);
    expect(settled.map(({ status }) => status)).toEqual(['fulfilled', 'fulfilled']);
  });

  it('skips the residual pass when the lint pass fails', async () => {
    const order: string[] = [];
    const settled = await settledBeside(
      () => Promise.reject(new Error('lint failed')),
      () => {
        order.push('residual');
        return residual();
      },
      { configs: crowd },
    );

    expect(order).toEqual([]);
    expect(settled.map(({ status }) => status)).toEqual(['rejected', 'fulfilled']);
  });
});
