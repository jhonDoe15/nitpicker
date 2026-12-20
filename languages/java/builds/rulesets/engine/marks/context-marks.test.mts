import path from 'node:path';
import { afterEach, describe, expect, it } from 'vitest';
import { temporaryTrees } from '../../../../test-support/temporary-trees.mts';
import { contextMarkRules, readContextMarks, withoutContextMarks } from './context-marks.mts';

const trees = temporaryTrees('nitpicker-marks-');
afterEach(trees.cleanup);

function reportDir(): string {
  return trees.tree();
}

const row = (rule: string, file: string, line: number) => ({
  rule,
  file,
  line,
  column: 1,
  message: rule,
});

describe('context marks', () => {
  it('asks the engine for every mark rule as an XPath rule that reports where a fact clears a line', () => {
    expect(contextMarkRules().map(({ name, port, vouch }) => [name, port, vouch])).toEqual([
      ['NitpickerMarkStartUpThread', '', false],
      ['NitpickerMarkPacedSleep', '', false],
    ]);
    expect(contextMarkRules().every(({ xpath }) => xpath.includes('nitpicker:'))).toBe(true);
  });

  it('moves the marks out of the engine rows and answers for the rule each one clears', () => {
    const folder = reportDir();
    const file = path.join(folder, 'Worker.java');

    const rows = withoutContextMarks(folder, [
      row('Fast', file, 3),
      row('NitpickerMarkPacedSleep', file, 9),
      row('NitpickerMarkStartUpThread', file, 12),
    ]);
    const marked = readContextMarks(folder);

    expect(rows.map(({ rule }) => rule)).toEqual(['Fast']);
    expect(marked('thread-sleep', file, 9)).toBe(true);
    expect(marked('new-thread', file, 12)).toBe(true);
    expect(marked('new-thread', file, 9)).toBe(false);
    expect(marked('thread-sleep', file, undefined)).toBe(false);
    expect(readContextMarks(reportDir())('thread-sleep', file, 9)).toBe(false);
  });
});
