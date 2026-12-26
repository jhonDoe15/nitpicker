import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../../near-duplicates/test-support/javascript.mts';
import type { FactUnit } from '../../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from '../near-duplicates.mts';

const VERSIONS = /#versions$/u;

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
    tokens: 10,
    final: false,
    tree,
  }));
}

function identities(...sources: readonly (readonly [string, string])[]): string[] {
  const units = sources.flatMap(([file, text]) => unitsIn(file, text));
  return nearDuplicateFindings(units, { analyzerName: 'reuse', isExcepted: () => false }).map(
    ({ identity }) => identity,
  );
}

function reported(...sources: readonly (readonly [string, string])[]): number {
  return identities(...sources).length;
}

function identitiesBetween(left: string, right: string): string[] {
  return identities([left, copy()], [right, copy({ limit: 20 })]);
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
  ])('is one finding on the two modules: %s and %s', (left, right) => {
    expect(identitiesBetween(left, right)).toEqual([expect.stringMatching(VERSIONS)]);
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
    expect(identitiesBetween(left, right)).toEqual([expect.not.stringMatching(VERSIONS)]);
  });
});

describe('example programs', () => {
  it.each([
    ['examples/producer/Client.js', 'examples/consumer/Client.js'],
    ['examples/Producer.js', 'examples/Consumer.js'],
    ['src/main/java/shop/examples/Producer.js', 'src/main/java/shop/examples/Consumer.js'],
    ['shop-examples/producer/Client.js', 'mail-samples/reader/Client.js'],
    ['benchmarks/src/shop/Loops.js', 'benchmarks/src/shop/Trees.js'],
    ['shop-demo/pay/Client.js', 'quickstart/Client.js'],
  ])('are not compared with each other: %s and %s', (left, right) => {
    expect(reportedBetween(left, right)).toBe(0);
  });

  it.each([
    ['one example', 'examples/shop/src/Cart.js', 'examples/shop/src/Order.js'],
    ['one demo with several folders', 'shop-demo/pay/Client.js', 'shop-demo/mail/Client.js'],
    ['an example and the library', 'examples/shop/Cart.js', 'src/cart/Cart.js'],
    ['an app whose package is demo', 'src/main/java/demo/Cart.js', 'src/main/java/demo/Order.js'],
    [
      'an app about benchmarks',
      'src/main/java/shop/benchmark/Cart.js',
      'src/main/java/shop/benchmark/Order.js',
    ],
    [
      'one example with a package for examples',
      'examples/shop/src/main/java/examples/Cart.js',
      'examples/shop/src/main/java/examples/Order.js',
    ],
    ['a package about samples', 'src/stats/sample/Mean.js', 'src/stats/sample/Median.js'],
    ['files named after an example', 'src/ExampleReader.js', 'src/ExampleWriter.js'],
  ])('are still compared in %s', (_name, left, right) => {
    expect(reportedBetween(left, right)).toBe(1);
  });

  it('are still compared within one file', () => {
    const text = `${copy()}${copy({ name: 'loadMore', limit: 20 })}`;

    expect(reported(['examples/Producer.js', text])).toBe(1);
  });
});

describe('translations', () => {
  const words = [copy(), copy({ table: 'pedidos' })] as const;

  it.each([
    ['src/locales/en.js', 'src/locales/es.js'],
    ['src/i18n/en/labels.js', 'src/i18n/es/labels.js'],
    ['lang/pt-BR/labels.js', 'lang/pt_PT/labels.js'],
  ])('that differ only in text are left out: %s and %s', (left, right) => {
    expect(reported([left, words[0]], [right, words[1]])).toBe(0);
  });

  it.each([
    ['differ in a number', 'src/locales/en.js', 'src/locales/es.js', copy({ limit: 20 })],
    ['are equal', 'src/locales/en.js', 'src/locales/es.js', copy()],
    ['are in one language', 'src/locales/en/a.js', 'src/locales/en/b.js', words[1]],
    ['lie outside a locale folder', 'src/labels/en.js', 'src/labels/es.js', words[1]],
    ['are helpers of the i18n code', 'src/i18n/reader.js', 'src/i18n/writer.js', words[1]],
  ])('are still reported when they %s', (_name, left, right, other) => {
    expect(reported([left, words[0]], [right, other])).toBe(1);
  });
});
