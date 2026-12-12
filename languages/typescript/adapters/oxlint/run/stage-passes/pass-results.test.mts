import { describe, expect, it } from 'vitest';
import { unusedDirectiveMessage } from '../../../eslint/merge/directive-messages.mts';
import type { LintMessage, LintResult } from '../../plan/oxlint-shapes.mts';
import { mergeResults } from '../merged-results.mts';
import { mergedPassResults } from '../pass-directives.mts';

const BARE = 'Unused eslint-disable directive (no problems were reported).';

function unused(message: string): LintMessage {
  return { ruleId: undefined, message, severity: 1, line: 1, column: 1 };
}

function resultWith(message: LintMessage): LintResult {
  return { filePath: 'a.ts', messages: [message] };
}

function mergedMessages(plain: string, typed: string): string[] {
  const passes = [
    { typeAware: false, results: [resultWith(unused(plain))] },
    { typeAware: true, results: [resultWith(unused(typed))] },
  ];
  return mergedPassResults(passes).flatMap(({ messages }) =>
    messages.map(({ message }) => message),
  );
}

describe('the unused directives of a plain and a type-aware pass', () => {
  it('keeps the rules that neither pass used', () => {
    expect(
      mergedMessages(unusedDirectiveMessage(['a', 'b']), unusedDirectiveMessage(['b', 'c'])),
    ).toEqual([unusedDirectiveMessage(['b'])]);
  });

  it('drops a directive when the passes share no unused rule', () => {
    expect(mergedMessages(unusedDirectiveMessage(['a']), unusedDirectiveMessage(['c']))).toEqual(
      [],
    );
  });

  it('keeps a directive both passes report without naming a rule', () => {
    expect(mergedMessages(BARE, BARE)).toEqual([BARE]);
  });
});

describe('the results of several passes of one file', () => {
  it('orders the messages of a position by rule and then by text', () => {
    const message = (ruleId: string, text: string): LintMessage => ({
      ruleId,
      message: text,
      severity: 2,
      line: 3,
      column: 4,
    });
    const merged = mergeResults([
      { filePath: 'b.ts', messages: [message('r', 'second')] },
      { filePath: 'a.ts', messages: [message('r', 'second'), message('r', 'first')] },
      { filePath: 'a.ts', messages: [message('q', 'third')] },
    ]);

    expect(
      merged.map(({ filePath, messages }) => [filePath, messages.map((m) => m.message)]),
    ).toEqual([
      ['a.ts', ['third', 'first', 'second']],
      ['b.ts', ['second']],
    ]);
  });
});
