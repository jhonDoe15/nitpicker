import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { fieldOf, listOf, parseJson } from '../../../shared/values/readers.mts';
import { proofOf } from '../manifest.mts';
import { runProof } from '../proof.mts';
import { repository } from './repository.mts';

const repo = repository();
const clean = repo.commit({ 'src/p/A.java': 'class A {\n  int a = 1;\n}\n' });
const buggy = repo.commit({ 'src/p/A.java': 'class A {\n  int a = BUG;\n}\n' });
const broken = repo.commit({ BROKEN: 'yes\n' });
const example = repo.commit({ 'examples/a.ts': 'const a = BUG;\n' });

afterAll(() => {
  repo.remove();
});

function proofText(
  commit: string,
  extra: Readonly<Record<string, unknown>>,
  spot = 'src/p/A.java',
): string {
  const one = {
    name: 'one',
    kind: 'fix',
    repo: repo.url,
    commit,
    fixed: clean,
    files: [spot.split('/')[0]],
    at: [{ file: spot, lines: [1, 2] }],
    gateFiles: commit === broken ? ['BROKEN'] : [],
  };
  return JSON.stringify({ language: 'java', rules: ['bug'], cases: [one], ...extra });
}

function evidence(
  name: string,
  commit: string,
  extra: Readonly<Record<string, unknown>> = { gate: ['outside'] },
  spot?: string,
): unknown {
  const folder = path.join(repo.root, name);
  mkdirSync(folder, { recursive: true });
  writeFileSync(path.join(folder, 'proof.json'), proofText(commit, extra, spot));
  expect(runProof(repo.setup(), 'run', folder)).toBe(0);
  return parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
}

describe('comparing with the gate', () => {
  it('asks about what the gate reports on the problem, without the rule under proof', () => {
    const found = evidence('gated', buggy);
    const today = listOf(fieldOf(listOf(fieldOf(found, 'cases'))[0], 'today'));
    expect(
      today.map((one) => [fieldOf(one, 'rule'), fieldOf(one, 'message'), fieldOf(one, 'verdict')]),
    ).toEqual([['outside/seen', 'seen in src/p/A.java', 'unjudged']]);
    expect(fieldOf(found, 'comparedWith')).toBe(
      'every other engine rule, and what the gate reports with outside',
    );
  });

  it('does not count the gate as silent on a folder it does not lint', () => {
    const found = evidence(
      'examples',
      example,
      { language: 'typescript', gate: ['outside'] },
      'examples/a.ts',
    );
    expect(fieldOf(found, 'reasons')).toEqual([
      '1 findings are not judged',
      'one: not checked: the gate does not lint examples/a.ts',
      "no case shows a problem that today's rules miss",
    ]);
  });

  it('does not support a rule when an analyzer of the gate failed', () => {
    expect(fieldOf(evidence('failed', broken), 'reasons')).toEqual([
      '2 findings are not judged',
      "one: not checked: the gate's outside",
      "no case shows a problem that today's rules miss",
    ]);
  });

  it('refuses a gate entry that is not an analyzer name', () => {
    expect(() => proofOf(proofText(buggy, { gate: ['--fix'] }), repo.root)).toThrow(
      'gate takes analyzer names',
    );
  });
});
