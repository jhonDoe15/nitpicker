import { symlinkSync } from 'node:fs';
import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { useGitFixtures } from '../../../diff/git/test-support/git-repository.mts';
import { createJournal } from '../../dry-run/journal.mts';
import type { Original } from '../../dry-run/journal-types.mts';
import { countFindings, findingKeyOf } from '../judge-findings.mts';
import { fixesToLeaveOut } from './blame.mts';

const { temporaryRoot } = useGitFixtures();

const RUN = 'swap';
const ORIGINAL = 'a\nb\nc\nd\ne\nf\n';
const FIXED = 'A\nb\nc\nd\nE\nf\n';
const NEW_FINDING = { tool: 't', rule: 'new', path: 'm.txt' };

function bytes(text: string): { bytes: Buffer; mode: number } {
  return { bytes: Buffer.from(text), mode: 0o644 };
}

function eventAt(name: string, line: number) {
  return {
    recipe: RUN,
    safety: 'safe',
    files: [name],
    finding: { tool: 't', rule: 'old', path: name, line },
    lines: [[line, line] as const],
  };
}

function judged({
  added = NEW_FINDING,
  original,
  root = temporaryRoot('nitpicker-blame-'),
}: {
  readonly added?: typeof NEW_FINDING;
  readonly original: Original;
  readonly root?: string;
}) {
  const journal = createJournal(root);
  const file = `${journal.projectRoot}/m.txt`;
  journal.originals.set(file, original);
  journal.fixed.set(file, bytes(FIXED));
  journal.events = [eventAt(added.path, 1), eventAt(added.path, 5)];
  const run = { key: `${RUN}\0${added.path}`, id: RUN, files: new Set(['m.txt']), findings: [] };
  return fixesToLeaveOut([run], {
    journal,
    runs: [run],
    before: countFindings([]),
    after: countFindings(
      [added, { ...added, rule: 'other' }].map((finding) => ({
        ...finding,
        classification: 'enforceable',
      })),
    ),
    breaking: () => true,
    lines: new Map([
      [findingKeyOf(added), [5]],
      [findingKeyOf({ ...added, rule: 'other' }), [5]],
    ]),
    reasons: new Map([[run.key, ['adds t/new']]]),
  });
}

describe('fixesToLeaveOut', () => {
  it('leaves out only the edit whose lines carry the new finding', () => {
    expect(judged({ original: bytes(ORIGINAL) })).toEqual([
      { tool: 't', rule: 'old', path: 'm.txt', line: 5, lines: [[5, 5]], reason: 'adds t/new' },
    ]);
  });
  it('blames nothing for a file the fix created', () => {
    expect(judged({ original: {} })).toEqual([]);
  });
  it('blames nothing for a file it can no longer place', () => {
    const root = temporaryRoot('nitpicker-blame-');
    symlinkSync(path.join(root, 'gone'), path.join(root, 'm.txt'));

    expect(judged({ original: bytes(ORIGINAL), root })).toEqual([]);
  });
  it('blames nothing when a breaking finding shows up in a file no recipe changed', () => {
    expect(
      judged({ original: bytes(ORIGINAL), added: { ...NEW_FINDING, path: 'other.txt' } }),
    ).toEqual([]);
  });
});
