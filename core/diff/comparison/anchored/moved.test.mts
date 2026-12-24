import { describe, expect, it } from 'vitest';
import { repeatFindings } from '../../../../shared/engine-checks/stated-values/stated-values.mts';
import { sharedFactFindings } from '../../../../shared/rules/facts/evaluate.mts';
import type { Finding } from '../../../../shared/values/findings.mts';
import { compareFindings } from '../test-support/typed-compare.mts';

const REQUEST = { analyzerName: 'structure', exceptions: [] };

function repeated(file: string, subject: string, line = 5): Finding[] {
  const row = { rule: 'repeated-condition', file, line, message: subject, data: { subject } };
  return repeatFindings(REQUEST, [row]);
}

function functionFindings(file: string, needless: object, unread: object): Finding[] {
  const facts = {
    modules: [{ file, role: 'production' }],
    types: [],
    callables: [],
    needless: [{ file, line: 4, calls: 2, value: null, ...needless }],
    unread: [{ file, line: 4, calls: 2, ...unread }],
  };
  const rules = ['needless-parameter', 'unread-result-field'];
  return sharedFactFindings(facts, {
    language: 'typescript',
    analyzerName: 'structure',
    policy: {},
    rules,
  });
}

function save(file: string, { name = 'save', parameter = 'mode', fields = ['total'] } = {}) {
  return functionFindings(file, { name, parameter }, { name, fields });
}

function newRules(
  baseFindings: readonly Finding[],
  headFindings: readonly Finding[],
  insertedIn?: string,
): string[] {
  const span: [number, number] = [1, 9];
  const lines = { ranges: [span], inserted: [span], added: false, removed: false };
  const changedLines = new Map(insertedIn === undefined ? [] : [[insertedIn, lines]]);
  const touchedCode = { changedLines, isStrictRule: () => false };
  const { newFindings } = compareFindings({ baseFindings, headFindings, touchedCode });
  return newFindings.map((finding) => String(finding['rule']));
}

describe('a finding of a rename or a move', () => {
  it('stays old when the type, a member or the function is renamed', () => {
    const base = repeated('A.java', 'Loan isClosed()|!getStatus()=Status.HELD');
    expect(newRules(base, repeated('A.java', 'Debt isClosed()|!getStatus()=Status.HELD'))).toEqual(
      [],
    );
    expect(newRules(base, repeated('A.java', 'Loan zDone()|!getStatus()=Status.HELD'))).toEqual([]);
    expect(newRules(save('a.ts'), save('a.ts', { name: 'store' }))).toEqual([]);
    expect(newRules(save('a.ts'), save('a.ts', { parameter: 'kind' }))).toEqual([]);
  });

  it('stays old when the code moves to another file', () => {
    const subject = 'Loan isClosed()|isPaid()';
    expect(newRules(repeated('A.java', subject), repeated('B.java', subject), 'B.java')).toEqual(
      [],
    );
    expect(newRules(save('a.ts'), save('b.ts'), 'b.ts')).toEqual([]);
  });

  it('stays old when one of two unread fields goes while the function is renamed or moved', () => {
    const base = save('a.ts', { fields: ['total', 'raw'] });
    expect(newRules(base, save('a.ts', { name: 'store', fields: ['raw'] }))).toEqual([]);
    expect(newRules(base, save('b.ts', { fields: ['raw'] }), 'b.ts')).toEqual([]);
  });

  it('is new for a second unread field and for another default export', () => {
    const second = save('a.ts', { fields: ['total', 'raw'] });
    expect(newRules(save('a.ts'), second)).toEqual(['unread-result-field']);
    const moved = save('b/a.ts', { name: 'default' });
    expect(newRules(save('a.ts', { name: 'default' }), moved)).toEqual([]);
    expect(newRules(save('a.ts', { name: 'default' }), save('b.ts', { name: 'default' }))).toEqual([
      'needless-parameter',
      'unread-result-field',
    ]);
  });

  it('is new for another copy, another shape and another function', () => {
    const subject = 'Loan isClosed()|isPaid()';
    const base = repeated('A.java', subject);
    expect(newRules(base, [...base, ...repeated('B.java', subject)])).toEqual([
      'repeated-condition',
    ]);
    expect(newRules(base, repeated('A.java', 'Loan isClosed()|!isPaid()'))).toEqual([
      'repeated-condition',
    ]);
    expect(newRules(save('a.ts'), save('a.ts', { name: 'load', fields: ['error'] }))).toEqual([
      'unread-result-field',
    ]);
    expect(newRules(base, repeated('A.java', 'Loan isHeld()|isLate()'))).toEqual([
      'repeated-condition',
    ]);
    const other = save('a.ts', { name: 'load', parameter: 'size', fields: ['error'] });
    expect(newRules(save('a.ts'), other)).toEqual(['needless-parameter', 'unread-result-field']);
    expect(newRules(save('a.ts'), save('a.ts', { name: 'load' }), 'a.ts')).toEqual([
      'needless-parameter',
      'unread-result-field',
    ]);
  });
});
