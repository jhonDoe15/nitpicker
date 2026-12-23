import { describe, expect, it } from 'vitest';
import { reviewStraySemicolon } from './stray-semicolon.mts';

const RULE = 'com.puppycrawl.tools.checkstyle.checks.coding.OneStatementPerLineCheck';

function reported(source: string): number[] {
  const review = reviewStraySemicolon(() => source);
  return source
    .split('\n')
    .map((_text, index) => ({
      tool: 'checkstyle',
      path: 'Example.java',
      rule: RULE,
      identity: String(index),
      message: 'Only one statement per line allowed.',
      classification: 'enforceable' as const,
      location: { line: index + 1 },
    }))
    .flatMap(review)
    .map((finding) => finding.location?.line ?? 0);
}

describe('stray semicolons', () => {
  it('drops a line holding only an empty declaration', () => {
    expect(
      reported('enum Kind {\n  A, B; // last\n  ;\n  int code; /* c */\n  ; // why\n}'),
    ).toEqual([1, 2, 4, 6]);
  });

  it('keeps two statements on one line, also when the second ends on a later line', () => {
    const source = 'int i; ;\nvoid f() {\n  a(); b(\n  )\n  ;\n}';
    expect(reported(source)).toEqual([1, 2, 3, 4, 5, 6]);
    expect(reported('a(); int[] x = new int[] {1}\n;')).toEqual([1, 2]);
  });
});
