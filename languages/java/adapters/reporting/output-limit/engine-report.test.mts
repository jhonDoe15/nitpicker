import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { afterAll, describe, expect, it } from 'vitest';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { engineEnvironment } from '../../../../../shared/engine/engine-environment.config.mts';
import { OUTPUT_LIMIT_VARIABLE } from '../../../../../shared/report-output/fit-findings.mts';
import { compactJsonLines } from '../../../../../shared/values/json/pieces/json-pieces.mts';
import type { JavaFinding } from '../../typed/java-values.mts';
import { withinOutputLimit } from './output-limit.mts';

type Snapshot = { readonly findings: readonly JavaFinding[]; readonly [section: string]: unknown };

const engine = findEngine(engineEnvironment());
const folder = mkdtempSync(path.join(tmpdir(), 'fitted-report-'));

afterAll(() => rmSync(folder, { recursive: true, force: true }));

function finding(rule: string, index: number, extra: object = {}): JavaFinding {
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

function many(rule: string, count: number): JavaFinding[] {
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
  const environment = limitBytes === null ? {} : { [OUTPUT_LIMIT_VARIABLE]: String(limitBytes) };
  const fitted = withinOutputLimit(snapshot, 'java', environment);
  return `${[...compactJsonLines(fitted)].join('')}\n`;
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
    [
      'more rules are cut than the note names',
      64 * 1024,
      {
        findings: Array.from({ length: 30 }, (_, index) => finding(`Rule${String(index)}`, index)),
      },
    ],
    [
      'the report holds megabytes and stays long',
      2 * 1024 * 1024,
      { findings: [...many('Wide', 6000), ...many('Thin', 400)] },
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

  it('writes an object with a lone surrogate in a key as it arrived', () => {
    const snapshot = { findings: [], o: { '\ud800': 'x'.repeat(600) } };

    expect(written(snapshot, null)).toBe(expected(snapshot, null));
  });

  it('keeps a tool error whose rule name has a lone surrogate', () => {
    const snapshot = { findings: [finding('r\ud800', 0, { classification: 'tool-error' })] };

    expect(written(snapshot, 1)).toBe(expected(snapshot, 1));
  });

  it.each([
    ['a plan that is not JSON', 'nothing'],
    [
      'findings among the sections',
      '{"analyzer":"a","limitBytes":null,"findings":[],"sections":{"findings":[]}}',
    ],
    ['a findings file that is missing', plan({ findings: [] }, null, '{"file":"/no/such/file"}')],
  ])('fails on %s', (_, text) => {
    const failed = run(text);

    expect(failed.status).not.toBe(0);
    expect(failed.stderr).toContain('report-write');
  });
});
