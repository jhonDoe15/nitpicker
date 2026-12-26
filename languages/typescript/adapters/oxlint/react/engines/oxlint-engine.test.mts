import { describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../../shared/engine/engine-binary.mts';
import {
  removedAfterAll,
  reportedLines,
  writeStubEngine,
} from '../../test-support/engine-stub.mts';
import { reactAppProject, replayedOnce } from '../engine-replay/test-support/engine-replay.mts';

const STUB_MESSAGE = 'reported by the stub engine';

const queries = [
  "import { render, screen } from '@testing-library/react';",
  "it('finds the button', () => {",
  '  render(<button />);',
  "  screen.getByTestId('save');",
  '  // eslint-disable-next-line testing-library/no-test-id-queries -- the id is the contract',
  "  screen.getByTestId('cancel');",
  '  // eslint-disable-next-line testing-library/no-debugging-utils -- nothing to disable',
  "  screen.getByRole('button');",
  '});',
].join('\n');

const root = reactAppProject('nitpicker-oxlint-engine-', {
  compilerOptions: { types: [], lib: ['ES2022'] },
  files: { 'test/ui/queries.test.tsx': queries, 'test/ui/second.test.tsx': queries },
});

const stub = writeStubEngine(root, [
  ['test/ui/queries.test.tsx', 'testing-library/no-test-id-queries', 4, 3, STUB_MESSAGE, 4, 29],
  ['test/ui/queries.test.tsx', 'testing-library/no-test-id-queries', 6, 3, STUB_MESSAGE, 6, 29],
  ['test/ui/second.test.tsx', '!parse', 1, 1, ''],
]);

removedAfterAll(root);

function reported(engine: string): Promise<string[]> {
  return reportedLines(
    { root, patterns: ['test/**/*.tsx'], engine, environment: process.env },
    (file, { ruleId, line, column, endColumn, message }) =>
      ruleId === undefined || ruleId.startsWith('testing-library/')
        ? [file, line, column, endColumn, ruleId, message].join(' | ')
        : undefined,
  );
}

const runs = replayedOnce(reported, { stub, environment: process.env, platform: process.platform });

function placeOf(line: string): string[] {
  return line.split(' | ').slice(0, 5);
}

function hintOf(line: string): boolean {
  return line.split(' | ').slice(5).join(' | ').startsWith(`${STUB_MESSAGE}. `);
}

describe('testing-library rules handed to the engine', () => {
  it.skipIf(process.platform === 'win32')(
    'reports what the engine found, honours disable comments, and leaves unparsed files to the rules',
    () => {
      const lines = runs.stubbed;
      const replayed = lines.filter((line) => line.includes(STUB_MESSAGE));
      const own = lines.filter(
        (line) => line.includes('no-test-id-queries') && !replayed.includes(line),
      );

      expect(replayed.map(placeOf)).toEqual([
        ['queries.test.tsx', '4', '3', '29', 'testing-library/no-test-id-queries'],
      ]);
      expect(replayed.map(hintOf)).toEqual([true]);
      expect(own.map(placeOf)).toEqual([
        ['second.test.tsx', '4', '3', '29', 'testing-library/no-test-id-queries'],
      ]);
      expect(lines.filter((line) => line.includes('Unused eslint-disable directive'))).toHaveLength(
        2,
      );
    },
  );

  it.skipIf(findEngine(process.env) === undefined)(
    'gets the same report from the engine as from the rules themselves',
    () => {
      const { fromEngine, fromRules } = runs;

      expect(fromEngine).toEqual(fromRules);
      expect(fromEngine.filter((line) => line.includes('no-test-id-queries'))).toHaveLength(2);
    },
  );
});
