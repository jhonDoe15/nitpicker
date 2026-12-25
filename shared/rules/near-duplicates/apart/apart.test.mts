import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

type Copy = { readonly name?: string; readonly limit?: number; readonly table?: string };

function copy({ name = 'loadRows', limit = 10, table = 'orders' }: Copy = {}): string {
  return `function ${name}(store, query) {
  const rows = store.select('${table}', query.filter, ${String(limit)});
  const shown = rows.filter((row) => row.visible && !row.archived);
  audit.record('${table}', shown.length, query.user);
  return shown.map((row) => ({ id: row.id, total: row.total, owner: row.owner }));
}
`;
}

function unitsIn(file: string, text: string): FactUnit[] {
  return javascriptUnits(text, { file }).map(({ name, start, end, tree }) => ({
    file,
    name,
    start,
    end,
    tokens: 60,
    final: false,
    tree,
  }));
}

function reported(...sources: readonly (readonly [string, string])[]): number {
  const units = sources.flatMap(([file, text]) => unitsIn(file, text));
  return nearDuplicateFindings(units, { analyzerName: 'reuse', isExcepted: () => false }).length;
}

function reportedBetween(left: string, right: string): number {
  return reported([left, copy()], [right, copy({ limit: 20 })]);
}

describe('one module kept once per supported version', () => {
  it.each([
    ['spark/v3.5/src/Reader.js', 'spark/v4.1/src/Reader.js'],
    ['data/data-26/src/Reader.js', 'data/data-30/src/Reader.js'],
    ['flink-1.18/src/flink118/Reader.js', 'flink-1.20/src/flink120/Reader.js'],
    ['http-ee9/src/ee9/Reader.js', 'http-ee10/src/ee10/Reader.js'],
    ['src/access/v1/Reader.js', 'src/access/v2/Reader.js'],
    ['src/dumps/scala_2.12/Reader.js', 'src/dumps/scala_2.13/Reader.js'],
  ])('is not compared with its other version: %s and %s', (left, right) => {
    expect(reportedBetween(left, right)).toBe(0);
  });

  it.each([
    ['differently named files', 'spark/v3.5/src/Reader.js', 'spark/v4.1/src/Writer.js'],
    ['one version folder', 'spark/v3.5/src/a/Reader.js', 'spark/v3.5/src/b/Reader.js'],
    ['numbered folders', 'src/worker1/Reader.js', 'src/worker2/Reader.js'],
    ['numbered folders without a name', 'jobs/1/src/Reader.js', 'jobs/2/src/Reader.js'],
    ['a number inside a name', 'src/query2bit/src/Reader.js', 'src/query4bit/src/Reader.js'],
    ['two modules', 'http-ee9/src/Reader.js', 'mail-ee10/src/Reader.js'],
    ['a version and another folder', 'data-26/src/a/Reader.js', 'data-30/src/b/Reader.js'],
    ['two versions at once', 'data-26/src/v1/Reader.js', 'data-30/src/v2/Reader.js'],
    ['a module and its old version', 'data/src/Reader.js', 'data-30/src/Reader.js'],
    ['folders of another depth', 'data-26/src/Reader.js', 'data-30/src/main/Reader.js'],
  ])('is still compared in %s', (_name, left, right) => {
    expect(reportedBetween(left, right)).toBe(1);
  });
});
