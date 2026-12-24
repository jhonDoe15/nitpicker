import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { proofOf } from '../manifest.mts';
import { runProof } from '../proof.mts';
import { repository } from './repository.mts';

type Shape = Readonly<Record<string, unknown>>;

const repo = repository();
const clean = repo.commit({ 'src/p/A.java': 'class A {\n  int a = 1;\n}\n' });
const buggy = repo.commit({ 'src/p/A.java': 'class A {\n  int a = BUG;\n}\n' });
const untyped = repo.commit({ 'src/p/A.java': 'class A {\n  int a = BUG; // UNTYPED\n}\n' });

afterAll(() => {
  repo.remove();
});

function proofText(one: Shape, extra: Shape): string {
  const pinned = {
    name: 'one',
    repo: repo.url,
    commit: buggy,
    files: ['src'],
    at: [{ file: 'src/p/A.java', lines: [2, 2] }],
    ...one,
  };
  return JSON.stringify({ language: 'java', rules: ['bug'], cases: [pinned], ...extra });
}

function judgedTrue(name: string, one: Shape, extra: Shape = {}): unknown {
  const folder = path.join(repo.root, name);
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, 'proof.json'), proofText(one, extra));
  const run = (): unknown => {
    expect(runProof(repo.setup(), 'run', folder)).toBe(0);
    return parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
  };
  const found = listOf(fieldOf(listOf(fieldOf(run(), 'cases'))[0], 'findings'));
  const verdicts = found.map((finding) => [
    textOf(fieldOf(finding, 'key')),
    { verdict: 'true', reason: 'seen' },
  ]);
  writeFileSync(path.join(folder, 'judgements.json'), JSON.stringify(Object.fromEntries(verdicts)));
  return run();
}

describe('verdicts', () => {
  it('does not count a typed rule the comparison could not run as an unchecked file', () => {
    const found = judgedTrue('untyped', { kind: 'fix', commit: untyped, fixed: clean });
    expect(fieldOf(found, 'reasons')).toEqual([]);
    expect(fieldOf(found, 'status')).toBe('supported');
  });

  it('accepts a fact whose rows are right without comparing it', () => {
    const found = judgedTrue('fact', { kind: 'sample' }, { fact: true });
    expect(fieldOf(found, 'status')).toBe('fact-holds');
    expect(fieldOf(found, 'comparedWith')).toBe(
      'nothing: a fact is checked for wrong rows, not for what it adds',
    );
  });

  it('does not accept a fact with no row judged true', () => {
    const found = judgedTrue('empty', { kind: 'sample', commit: clean }, { fact: true });
    expect(fieldOf(found, 'reasons')).toEqual(['no row is judged true']);
  });

  it('refuses to compare a fact with the gate', () => {
    expect(() =>
      proofOf(proofText({ kind: 'sample' }, { fact: true, gate: ['rust'] }), repo.root),
    ).toThrow('a fact is not compared');
  });
});
