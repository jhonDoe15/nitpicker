import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../engine/engine-binary.mts';
import { engineEnvironment } from '../../engine/engine-environment.config.mts';
import { compactJsonLines } from '../../values/json/pieces/json-pieces.mts';
import { OUTPUT_LIMIT_RULE, fitFindings, outputLimitMessage } from '../fit-findings.mts';

const NOTE_RESERVE_BYTES = 64 * 1024;

type Snapshot = { readonly findings: readonly object[]; readonly [section: string]: unknown };

const engine = findEngine(engineEnvironment());
const folder = mkdtempSync(path.join(tmpdir(), 'fitted-report-'));

afterAll(() => rmSync(folder, { recursive: true, force: true }));

function finding(rule: string, index: number, extra: object = {}): object {
  return {
    tool: 'pmd',
    rule,
    path: `src/F${String(index)}.java`,
    message: `é "quoted" \n\u2028 \ud800 ${'x'.repeat(300)}`,
    line: 1.5e21,
    classification: 'enforceable',
    ...extra,
  };
}

function many(rule: string, count: number): object[] {
  return Array.from({ length: count }, (_, index) => finding(rule, index));
}

function run(plan: string): ReturnType<typeof spawnSync> {
  const file = path.join(folder, 'plan.json');
  writeFileSync(file, plan);
  return spawnSync(engine ?? '', ['report-write', '--in', file], {
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  });
}

function plan(snapshot: Snapshot, limitBytes: number | null, part: string): string {
  const sections = JSON.stringify({ ...snapshot, findings: undefined });
  return `{"analyzer":"java","limitBytes":${String(limitBytes)},"findings":[${part}],"sections":${sections}}`;
}

function written(snapshot: Snapshot, limitBytes: number | null): unknown {
  const items = snapshot.findings.map((each) => JSON.stringify(each)).join(',');
  return run(plan(snapshot, limitBytes, `{"items":[${items}]}`)).stdout;
}

function expected(snapshot: Snapshot, limitBytes: number | null): string {
  const rest = Buffer.byteLength(JSON.stringify({ ...snapshot, findings: [] }));
  const fitted = fitFindings(
    snapshot.findings,
    (limitBytes ?? Number.MAX_SAFE_INTEGER) - rest - NOTE_RESERVE_BYTES,
  );
  const note = {
    tool: 'java',
    rule: OUTPUT_LIMIT_RULE,
    path: '.',
    identity: OUTPUT_LIMIT_RULE,
    message: outputLimitMessage('java', fitted.cut, limitBytes ?? 0),
    classification: 'tool-error',
  };
  const findings = fitted.cut.length === 0 ? snapshot.findings : [...fitted.findings, note];
  return `${[...compactJsonLines({ ...snapshot, findings })].join('')}\n`;
}

const NESTED = Array.from({ length: 300 }, (_, index) => ({ from: `m${String(index)}` }));

describe.skipIf(engine === undefined)('the report the engine writes', () => {
  it.each<[string, Snapshot]>([
    ['nothing', { findings: [] }],
    ['a few findings', { findings: many('Wide', 3), imports: { a: ['b'] }, runNotes: ['n'] }],
    ['a long list of findings', { findings: many('Wide', 300), runNotes: ['n'] }],
    ['a long section', { findings: many('Wide', 2), imports: { deep: { edges: NESTED } } }],
    ['a finding holding a long list', { findings: [finding('Wide', 0, { related: NESTED })] }],
  ])('is the text Node writes for %s', (_, snapshot) => {
    expect(written(snapshot, null)).toBe(expected(snapshot, null));
  });

  it.each<[string, number, Snapshot]>([
    ['it fits', 1024 * 1024, { findings: many('Wide', 20) }],
    ['one rule is left out', 128 * 1024, { findings: [...many('Wide', 200), ...many('Thin', 30)] }],
    [
      'rules of one size are cut in the order of their names',
      100 * 1024,
      { findings: [...many('b_rule', 40), ...many('B-rule', 40), ...many('a.rule', 40)] },
    ],
    [
      'tool errors stay',
      64 * 1024,
      {
        findings: [...many('Wide', 90), finding('Wide', 1, { classification: 'tool-error' })],
        runNotes: ['n'],
      },
    ],
  ])('leaves out what Node leaves out when %s', (_, limit, snapshot) => {
    expect(written(snapshot, limit)).toBe(expected(snapshot, limit));
  });

  it('reads findings from a file, in the order of the parts', () => {
    const snapshot = { findings: many('Wide', 3) };
    const [first, ...rest] = snapshot.findings.map((each) => JSON.stringify(each));
    const lines = path.join(folder, 'findings.jsonl');
    writeFileSync(lines, `${rest.join('\n')}\n`);
    const parts = `{"items":[${first ?? ''}]},{"file":${JSON.stringify(lines)}}`;

    expect(run(plan(snapshot, null, parts)).stdout).toBe(expected(snapshot, null));
  });

  it.each([
    ['a plan that is not JSON', 'nothing'],
    ['a findings file that is missing', plan({ findings: [] }, null, '{"file":"/no/such/file"}')],
  ])('fails on %s', (_, text) => {
    const failed = run(text);

    expect(failed.status).not.toBe(0);
    expect(failed.stderr).toContain('report-write');
  });
});
