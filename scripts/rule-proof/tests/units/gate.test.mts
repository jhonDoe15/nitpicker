import { writeFileSync } from 'node:fs';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { gateOthers, type GateRun } from '../../gate/gate.mts';
import { proofOf } from '../../manifest.mts';
import type { Finding } from '../../observe.mts';
import { repository } from '../repository.mts';

const GATE = `
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import path from 'node:path';
const out = process.argv[process.argv.indexOf('--output') + 1];
const { rows, errors } = JSON.parse(readFileSync('gate.json', 'utf8'));
if (rows === undefined) {
  process.stderr.write('gate stopped');
  process.exit(5);
}
mkdirSync(out, { recursive: true });
const found = rows.map((line) => ({
  tool: 'outside', rule: 'seen', path: 'src/a.ts', message: readFileSync('package.json', 'utf8'), location: { line },
}));
writeFileSync(path.join(out, 'findings.json'), JSON.stringify(found));
if (errors !== undefined) writeFileSync(path.join(out, 'tool-errors.json'), JSON.stringify(errors));
`;
const PACKAGE = '{"name":"own"}';

const repo = repository();
writeFileSync(path.join(repo.root, 'fake-gate.mjs'), GATE);

afterAll(() => {
  repo.remove();
});

function gateRun(report: unknown): GateRun {
  const commit = repo.commit({
    'src/a.ts': 'one\ntwo\nthree\n',
    'package.json': PACKAGE,
    'gate.json': JSON.stringify(report),
  });
  const { engine, store } = repo.setup();
  const value = {
    language: 'typescript',
    rules: ['bug'],
    gate: ['outside'],
    cases: [
      {
        name: 'one',
        kind: 'fix',
        repo: repo.url,
        commit,
        fixed: commit,
        files: ['src', 'package.json', 'gate.json'],
        at: [{ file: 'src/a.ts', lines: [1, 3] }],
      },
    ],
  };
  const proof = proofOf(JSON.stringify(value), path.join(repo.root, 'proof'));
  const gate = path.join(repo.root, 'fake-gate.mjs');
  const [one] = proof.cases;
  if (one === undefined) {
    throw new Error('the proof has no case');
  }
  return { engine: { ...engine, gate }, store, proof, one, version: 'commit' };
}

function known(file: string, line: number, rule: string): Finding {
  return { file, line, rule, column: 1, message: 'known' };
}

describe('asking the gate about a case', () => {
  it('leaves out only what another rule of the same name already reports on that line', () => {
    const others = [
      known('src/b.ts', 1, 'seen'),
      known('src/a.ts', 2, 'seen'),
      known('src/a.ts', 1, 'other'),
      known('src/a.ts', 3, 'seen'),
    ];

    expect(gateOthers(gateRun({ rows: [1, 3] }), others)).toEqual({
      others: [
        {
          file: 'src/a.ts',
          rule: 'outside/seen',
          line: 1,
          column: 0,
          message: PACKAGE,
          key: '5902547e8e62',
        },
      ],
      unread: [],
    });
  });

  it('names the rule of a tool that failed', () => {
    const report = { rows: [], errors: [{ tool: 'outside', rule: 'seen' }] };

    expect(gateOthers(gateRun(report), [])).toEqual({
      others: [],
      unread: ["the gate's outside (seen)"],
    });
  });

  it('fails when the gate writes no report', () => {
    expect(() => gateOthers(gateRun({}), [])).toThrow('the gate failed (5): gate stopped');
  });
});
