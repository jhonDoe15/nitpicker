import { describe, expect, it } from 'vitest';
import { evidenceOf, keyed, type CaseRun, type Keyed } from '../../evaluate.mts';
import type { Finding } from '../../observe.mts';
import { sampleProof } from './samples.mts';

const PROOF = sampleProof();

function found(key: string, rule: string, line: number): Keyed {
  return { key, rule, file: 'A.java', line, column: 1, message: 'm' };
}

function listed({ key, rule, file, line, message }: Keyed, verdict: string): unknown {
  return { key, rule, file, line, message, verdict };
}

function runsOf(before: readonly Keyed[]): CaseRun[] {
  return PROOF.cases.map((one) => ({ one, before, after: [], others: [], unread: [] }));
}

describe('the evidence of a proof', () => {
  it('orders the findings of one file by line, then rule, then key', () => {
    const [last, third, second, first] = [
      found('b', 'two', 4),
      found('b', 'one', 4),
      found('a', 'one', 4),
      found('z', 'two', 2),
    ];
    const before = [last, third, second, first];

    expect(evidenceOf(PROOF, runsOf(before), {}).cases.flatMap((run) => run.findings)).toEqual(
      [first, second, third, last].map((finding) => listed(finding, 'unjudged')),
    );
  });

  it('does not support a rule with a finding judged false', () => {
    const finding = found('a', 'bug', 1);

    const evidence = evidenceOf(PROOF, runsOf([finding]), {
      a: { verdict: 'false', reason: 'seen' },
    });

    expect(evidence.reasons).toEqual([
      '1 findings are false',
      "no case shows a problem that today's rules miss",
    ]);
  });
});

describe('the key of a finding', () => {
  it('does not read any line for a finding that names none', () => {
    const whole: Finding = { file: 'A.java', rule: 'bug', line: 0, column: 0, message: 'm' };
    const observed = { findings: [whole], unread: [] };

    expect(keyed(observed, () => 'first text')).toEqual(keyed(observed, () => 'other text'));
  });
});
