import { describe, expect, it, vi } from 'vitest';
import { engineStepOutput } from '../../../../../../shared/engine/engine-files.mts';
import { UNANSWERED } from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { FactUnit } from '../../../../../../shared/rules/facts/typed/fact-types.mts';
import type { RustContext, RustSource } from '../../../rust-types.mts';
import { engineUnits, type RustFunction } from '../engine-facts.mts';

vi.mock('../../../../../../shared/engine/engine-files.mts', async (importOriginal) => ({
  ...(await importOriginal<typeof import('../../../../../../shared/engine/engine-files.mts')>()),
  engineStepOutput: vi.fn(),
}));

const context: RustContext = {
  projectRoot: '/project',
  liveRoot: '/project',
  environment: {},
  timeoutMs: 60_000,
  targetDirectory: '/project/target',
  snapshot: 'head',
};

function source(file: string, testLines: RustSource['testLines'] = []): RustSource {
  return { path: file, text: '', test: false, testLines };
}

function unit(file: string, start: number, end: number): FactUnit {
  return {
    file,
    name: `${file}:${String(start)}-${String(end)}`,
    start,
    end,
    tokens: 1,
    final: false,
    tree: { kind: 'block', children: [] },
  };
}

function fn(file: string, start: number, end: number, test: boolean): RustFunction {
  return {
    file,
    name: 'function',
    start,
    end,
    test,
    lines: end - start + 1,
    parameters: 0,
    statements: 1,
    maxControlNesting: 0,
    complexity: 1,
  };
}

function collect(
  sources: readonly RustSource[],
  functions: readonly RustFunction[],
  units: readonly FactUnit[],
): FactUnit[] | undefined {
  const rows = [...Map.groupBy(units, ({ file }) => file)].map(([path, nearDuplicateUnits]) => ({
    path,
    nearDuplicateUnits,
  }));
  vi.mocked(engineStepOutput).mockReturnValueOnce(rows);
  return engineUnits(context, sources, functions);
}

describe('Rust near-duplicate units outside test functions', () => {
  it('uses only test functions of the same file, with inclusive containment of both ends', () => {
    const files = ['src/a.rs', 'src/b.rs', 'src/c.rs'];
    const functions = [fn('src/a.rs', 10, 20, true), fn('src/a.rs', 30, 40, false)];
    const spans = [
      [9, 10],
      [10, 20],
      [11, 19],
      [20, 20],
      [20, 21],
      [30, 40],
    ] as const;
    const units = files.flatMap((file) => spans.map(([start, end]) => unit(file, start, end)));

    expect(
      collect(
        files.map((file) => source(file)),
        functions,
        units,
      ),
    ).toEqual(
      units.filter((found) => !(found.file === files[0] && found.start >= 10 && found.end <= 20)),
    );
  });

  it('keeps test-line exclusions and ignores reports for unknown sources', () => {
    const units = [unit('src/a.rs', 2, 3), unit('src/a.rs', 8, 9), unit('missing.rs', 8, 9)];

    expect(collect([source('src/a.rs', [[1, 4]])], [], units)).toEqual([units[1]]);
  });

  it('matches the full scan for interleaved files and overlapping test functions', () => {
    const files = Array.from({ length: 30 }, (_, index) => `src/file${String(index)}.rs`);
    const functions = files
      .flatMap((file, index) => [
        fn(file, 10, 30, index % 2 === 0),
        fn(file, 20, 50, index % 3 === 0),
        fn(file, 60, 90, false),
      ])
      .reverse();
    const units = files.flatMap((file) =>
      Array.from({ length: 100 }, (_, start) => unit(file, start, start + 3)),
    );
    const expected = units.filter(
      (found) =>
        !functions.some(
          (candidate) =>
            candidate.test &&
            candidate.file === found.file &&
            candidate.start <= found.start &&
            found.end <= candidate.end,
        ),
    );

    expect(
      collect(
        files.map((file) => source(file)),
        functions,
        units,
      ),
    ).toEqual(expected);
  });

  it('does not revisit functions from other files for each unit', () => {
    let testReads = 0;
    const functions = Array.from({ length: 1000 }, (_, index) => ({
      ...fn(`src/other${String(index)}.rs`, 1, 100, true),
      get test() {
        testReads += 1;
        return true;
      },
    }));
    const units = Array.from({ length: 1000 }, (_, start) => unit('src/main.rs', start, start));

    expect(collect([source('src/main.rs')], functions, units)).toEqual(units);
    expect(testReads).toBe(functions.length);
  });

  it.each([undefined, UNANSWERED])('keeps an unanswered engine result as %s', (answer) => {
    vi.mocked(engineStepOutput).mockReturnValueOnce(answer);

    expect(engineUnits(context, [], [])).toBeUndefined();
  });
});
