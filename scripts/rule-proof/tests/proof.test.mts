import { execFileSync } from 'node:child_process';
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { fieldOf, listOf, parseJson, textOf } from '../../../shared/values/readers.mts';
import { main, runProof, type Setup } from '../proof.mts';

const ENGINE = `#!/usr/bin/env node
const fs = require('node:fs');
const args = process.argv.slice(2);
const after = (flag) => args[args.indexOf(flag) + 1];
if (args[0] === 'list-rules') {
  process.stdout.write(JSON.stringify([{ id: 'bug', group: 'engine' }, { id: 'todo', group: 'engine' }]));
  process.exit(0);
}
const rules = after('--rules').split(',');
const findings = [];
for (const file of fs.readFileSync(after('--files'), 'utf8').split('\\n').filter(Boolean)) {
  fs.readFileSync(file, 'utf8').split('\\n').forEach((text, index) => {
    for (const rule of rules) {
      if (text.includes(rule.toUpperCase())) {
        findings.push({ file, rule, line: index + 1, column: 1, message: rule + ' here' });
      }
    }
  });
}
fs.writeFileSync(after('--out'), JSON.stringify({ findings, handBacks: [] }));
`;

let root = '';
let repo = '';
let before = '';
let fixed = '';

function git(...args: string[]): string {
  const identity = ['-c', 'user.name=test', '-c', 'user.email=test@example.invalid'];
  return execFileSync('git', ['-C', repo, ...identity, ...args], { encoding: 'utf8' }).trim();
}

function commit(text: string): string {
  writeFileSync(path.join(repo, 'src/A.java'), text);
  git('add', '.');
  git('commit', '--quiet', '--message', 'change');
  return git('rev-parse', 'HEAD');
}

beforeAll(() => {
  root = mkdtempSync(path.join(tmpdir(), 'rule-proof-test-'));
  repo = path.join(root, 'repo');
  mkdirSync(path.join(repo, 'src'), { recursive: true });
  execFileSync('git', ['init', '--quiet', repo]);
  git('config', 'uploadpack.allowFilter', 'true');
  git('config', 'uploadpack.allowAnySHA1InWant', 'true');
  before = commit('class A {\n  int a = BUG; // TODO\n}\n');
  fixed = commit('class A {\n  int a = 1;\n}\n');
  writeFileSync(path.join(root, 'engine'), ENGINE);
  chmodSync(path.join(root, 'engine'), 0o755);
});

afterAll(() => {
  rmSync(root, { recursive: true, force: true });
});

function proofFolder(name: string): string {
  const folder = path.join(root, name);
  mkdirSync(folder, { recursive: true });
  const fix = {
    name: 'one',
    kind: 'fix',
    repo: `file://${repo}`,
    commit: before,
    fixed,
    files: ['src'],
    at: [{ file: 'src/A.java', lines: [2, 2] }],
  };
  writeFileSync(
    path.join(folder, 'proof.json'),
    JSON.stringify({ language: 'java', rules: ['bug'], cases: [fix] }),
  );
  return folder;
}

function setup(printed: string[]): Setup {
  return {
    engine: { binary: path.join(root, 'engine'), xpathRules: 'unused', root },
    cache: path.join(root, 'cache'),
    print: (text) => printed.push(text),
  };
}

function judge(folder: string, verdicts: Readonly<Record<string, string>>): void {
  const evidence = parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8'));
  const [one] = listOf(fieldOf(evidence, 'cases'));
  const judgements = Object.entries(verdicts).flatMap(([list, verdict]) =>
    listOf(fieldOf(one, list)).map((found) => [
      textOf(fieldOf(found, 'key')),
      { verdict, reason: 'seen' },
    ]),
  );
  writeFileSync(
    path.join(folder, 'judgements.json'),
    JSON.stringify(Object.fromEntries(judgements)),
  );
}

function statusOf(folder: string): unknown {
  return fieldOf(parseJson(readFileSync(path.join(folder, 'evidence.json'), 'utf8')), 'status');
}

describe('rule proof', () => {
  it('supports a rule only after its findings are judged', () => {
    const folder = proofFolder('judged');
    expect(runProof(setup([]), 'run', folder)).toBe(0);
    expect(statusOf(folder)).toBe('not-supported');

    judge(folder, { findings: 'true', today: 'unrelated' });
    runProof(setup([]), 'run', folder);

    expect(statusOf(folder)).toBe('supported');
    expect(runProof(setup([]), 'check', folder)).toBe(0);
  });

  it('writes the same bytes on every run and reports a change', () => {
    const folder = proofFolder('stable');
    runProof(setup([]), 'run', folder);
    const first = readFileSync(path.join(folder, 'evidence.json'), 'utf8');
    runProof(setup([]), 'run', folder);
    expect(readFileSync(path.join(folder, 'evidence.json'), 'utf8')).toBe(first);

    writeFileSync(path.join(folder, 'evidence.json'), '{"cases": []}');
    const printed: string[] = [];

    expect(runProof(setup(printed), 'check', folder)).toBe(1);
    expect(printed.join('')).toContain('one: new ');
  });

  it('lists what is left to judge', () => {
    const printed: string[] = [];
    runProof(setup(printed), 'pending', proofFolder('pending'));
    expect(printed.join('')).toContain('[true|false|debatable] one src/A.java:2 bug: bug here');
  });

  it('refuses an unknown verb', () => {
    expect(main(['prove', 'x'], root)).toBe(2);
  });
});
