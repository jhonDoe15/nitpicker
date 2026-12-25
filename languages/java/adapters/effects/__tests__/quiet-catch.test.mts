import { describe, expect, it } from 'vitest';
import { withoutCoveredLines } from '../effects-findings.mts';

const at = (rule: string, line: number) => ({
  tool: 'pmd',
  rule,
  path: 'src/A.java',
  location: { line },
});
const fact = (rule: string, line: number) => ({
  rule,
  className: 'shop.A',
  fileName: 'A.java',
  path: 'src/A.java',
  line,
  firstLine: 1,
  verdict: 'exempt',
});

describe('the catch clauses the engine shows to be around reads only', () => {
  const swallowed = 'SpringNoSwallowedTransactionException';

  it('drops the finding on the line of the clause and on no other line', () => {
    const findings = [at(swallowed, 3), at(swallowed, 9)];

    expect(withoutCoveredLines(findings, [fact(swallowed, 9)])).toEqual([at(swallowed, 3)]);
  });

  it('exempts no loop finding on the lines around the clause', () => {
    const findings = [at('IoCallInLoop', 9)];

    expect(withoutCoveredLines(findings, [fact(swallowed, 9)])).toEqual(findings);
  });
});
