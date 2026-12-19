import { describe, expect, it } from 'vitest';
import { closingReferences, fixedComment, fixingPullRequests, windowStart } from './issue-text.mts';

describe('closingReferences', () => {
  it('finds every keyword form GitHub accepts', () => {
    const text = 'Fixes #1\nfixed #2. Closes: #3, resolves #4\nclose #5 and Resolved #6';
    expect(closingReferences(text)).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it('takes every issue of a list after one keyword', () => {
    expect(closingReferences('Fixes #10, #11 and #12 #13')).toEqual([10, 11, 12, 13]);
  });

  it('ignores mentions without a keyword', () => {
    expect(closingReferences('Part of #20, follows #21, prefix #22, see fixes in #23')).toEqual([]);
  });

  it('skips negations, quotes, code blocks and keywords split from their issue', () => {
    const text = 'Does not fix #30\n> Fixes #31\n```\nFixes #32\n```\nFix\n#33\nFixes #34';
    expect(closingReferences(text)).toEqual([34]);
  });

  it('reports each issue once, in order', () => {
    expect(closingReferences('Fixes #9\nFixes #3\nfixes #9')).toEqual([3, 9]);
  });
});

describe('fixingPullRequests', () => {
  it('reads the pull requests back from the comments the script posts', () => {
    expect(
      fixingPullRequests([fixedComment(42), 'unrelated #7', fixedComment(40), fixedComment(42)]),
    ).toEqual([40, 42]);
  });

  it('ignores comments that only quote the format', () => {
    expect(
      fixingPullRequests(['> Fixed on `integration` by #5.', 'Not fixed on `integration` by #6']),
    ).toEqual([]);
  });
});

describe('windowStart', () => {
  it('starts a few days before the latest main merge', () => {
    const start = windowStart(
      ['2026-12-01T10:00:00Z', '2026-12-18T10:04:00Z', '2026-12-05T00:00:00Z', ''],
      new Date('2026-12-20T00:00:00Z'),
    );
    expect(start).toBe('2026-12-15');
  });

  it('falls back to the last 30 days without a main merge', () => {
    expect(windowStart([], new Date('2026-12-31T00:00:00Z'))).toBe('2026-12-01');
  });
});
