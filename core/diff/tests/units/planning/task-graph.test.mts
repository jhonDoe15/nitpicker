import { describe, expect, it } from 'vitest';
import { runTaskGraph } from '../../../execution/graph/task-graph.mts';
import {
  cancelledOutcome,
  skippedOutcome,
  summarizeOutcomes,
} from '../../../execution/graph/outcomes.mts';
import { createProgressReporter } from '../../../execution/progress.mts';
import { selectAnalyzers } from '../../../execution/selection/select-analyzers.mts';
import { resolveMetadata } from '../../../sharding/metadata.mts';
import {
  partialMetadataOf,
  resolvedAnalyzerMetadata,
} from '../../../execution/report/analyzer-metadata.mts';
import { attempt } from '../../../../../shared/values/attempt/attempt.mts';

const task = (name: string, extra: Readonly<Record<string, unknown>> = {}) => ({
  name,
  dependencies: [],
  concurrencyWeight: 1,
  timeoutMs: 1,
  acceptedExitCodes: [0],
  invocation: { command: 'node', args: [] },
  ...extra,
});

async function runAborting(tasks: readonly unknown[], maxParallel: number) {
  const controller = new AbortController();
  const started: string[] = [];
  const result = await runTaskGraph(tasks, {
    maxParallel,
    memoryMegabytes: 1,
    signal: controller.signal,
    execute: ({ name }: { readonly name: string }) => {
      started.push(name);
      controller.abort();
      return Promise.resolve({ findings: [] });
    },
  });
  return { started, errors: result.errors.map(({ name }) => name) };
}

describe('a task graph that cannot run', () => {
  it.each([
    [{ maxParallel: 0 }, 'maxParallel must be a positive integer'],
    [{ maxParallel: 1.5 }, 'maxParallel must be a positive integer'],
  ])('rejects %j', async (options, message) => {
    await expect(runTaskGraph([], options)).rejects.toThrow(new TypeError(message));
  });

  it('starts nothing after it is cancelled', async () => {
    const controller = new AbortController();
    controller.abort();

    const result = await runTaskGraph([task('a')], {
      signal: controller.signal,
      execute: () => Promise.reject(new Error('started')),
    });

    expect(result.errors.map(({ message }) => message)).toStrictEqual([
      cancelledOutcome('a').error,
    ]);
  });

  it.each([
    ['its group', { concurrencyGroup: 'g' }, 2],
    ['a free slot', {}, 1],
  ])('starts no task that was waiting for %s when cancelled', async (_name, extra, parallel) => {
    const run = await runAborting([task('a', extra), task('b', extra)], parallel);

    expect(run).toStrictEqual({ started: ['a'], errors: ['b'] });
  });
});

describe('outcomes of a task graph', () => {
  it('skips silently after a missing dependency that left no error', () => {
    expect(skippedOutcome('b', { name: 'a', missing: true })).toStrictEqual({
      name: 'b',
      elapsedMs: 0,
    });
    expect(summarizeOutcomes([{ name: 'a', report: {} }]).errors).toStrictEqual([]);
  });
});

describe('progress of a task without a duration', () => {
  it('shows the duration as not a number', () => {
    const lines: string[] = [];
    const report = createProgressReporter({
      write: (line: string) => lines.push(line),
      label: 'head',
      total: 1,
    });

    report({ name: 'lint', status: 'done', elapsedMs: undefined });

    expect(lines[0]?.startsWith('nitpicker: head lint done (')).toBe(true);
  });
});

describe('selected analyzers', () => {
  it('brings the dependencies of a selected analyzer', () => {
    const catalog = [{ name: 'crap', dependencies: ['coverage'] }, { name: 'coverage' }];

    expect(selectAnalyzers(catalog, ['crap'])).toStrictEqual(catalog);
  });

  it('rejects a dependency the catalog does not hold', () => {
    expect(() => selectAnalyzers([{ name: 'crap', dependencies: ['coverage'] }], ['crap'])).toThrow(
      new Error('Analyzer crap requires unknown analyzer coverage'),
    );
  });
});

describe('a resolver that fails after the version resolved', () => {
  it('keeps what did resolve beside its error', () => {
    const analyzer = {
      resolveVersion: () => '2',
      resolveConfigurationHash: () => {
        throw new Error('no policy');
      },
    };

    const failure = attempt(() =>
      resolvedAnalyzerMetadata(analyzer, { liveProjectRoot: '.', policyRoot: '.' }),
    );

    expect(failure.ok ? undefined : partialMetadataOf(failure.error)).toStrictEqual({
      version: '2',
    });
    expect(partialMetadataOf(new Error('other'))).toBeUndefined();
  });
});

describe('analyzer metadata of shards', () => {
  const request = { inputRoot: '.', warn: () => undefined, policyRoot: '/policy' };
  const failing = () => {
    throw new Error('no tool');
  };

  it('reports one error for an analyzer that fails twice', () => {
    const analyzers = [
      {
        name: 'lint',
        version: 'unresolved',
        resolveVersion: failing,
        resolveConfigurationHash: failing,
      },
      { name: 'fixed', configurationHash: 'h' },
    ];

    const { errors, metadata } = resolveMetadata({
      ...request,
      analyzers,
      liveProjectRoot: '/live',
    });

    expect(errors).toStrictEqual([{ tool: 'lint', snapshot: 'aggregation', message: 'no tool' }]);
    expect(metadata.get(analyzers[0])?.version).toBe('unknown');
  });
});
