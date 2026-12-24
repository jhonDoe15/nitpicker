import { describe, expect, it } from 'vitest';
import { findingFactory } from '../../finding/review-finding.mts';
import type { Loose } from '../../test-support/loose-facts.mts';
import { fieldOf, listOf, textOf } from '../../../../../../../shared/values/readers.mts';
import { unboundedPoolFindings } from './unbounded-pools.mts';

function source(
  invocations: Loose[],
  { imports = [], test = false }: { imports?: string[]; test?: boolean } = {},
): Loose {
  return {
    file: 'src/main/kotlin/shop/Pools.kt',
    test,
    package: 'shop',
    imports: imports.map((path) =>
      path.endsWith('.*') ? { path: path.slice(0, -2), all: true } : { path, all: false },
    ),
    scopes: [
      { id: 0, k: 'class', name: 'Pools', qualified: 'Pools' },
      { id: 1, parent: 0, k: 'fun', name: 'start', line: 3 },
    ],
    invocations: invocations.map((invocation: Loose, index: number) => ({
      line: index + 4,
      scope: 1,
      arguments: [],
      ...invocation,
    })),
  };
}

function lines(file: Loose): string[] {
  const found: unknown = Reflect.apply(unboundedPoolFindings, undefined, [
    [file],
    { finding: findingFactory() },
  ]);
  return listOf(found).map((entry) => {
    const line = String(fieldOf(fieldOf(entry, 'location'), 'line'));
    return `${line} ${textOf(fieldOf(entry, 'rule'))} ${textOf(fieldOf(entry, 'symbol'))}`;
  });
}

const MAX = [{ text: '0' }, { text: 'Int.MAX_VALUE' }, { text: '60' }];

describe('UnboundedThreadPool on Kotlin sources', () => {
  it('reports a cached pool and a ThreadPoolExecutor with no maximum size', () => {
    const file = source(
      [
        { name: 'newCachedThreadPool', receiver: 'Executors' },
        { name: 'newCachedThreadPool', receiver: 'java.util.concurrent.Executors' },
        { name: 'ThreadPoolExecutor', arguments: MAX },
        { name: 'newCachedThreadPool' },
      ],
      {
        imports: [
          'java.util.concurrent.Executors',
          'java.util.concurrent.ThreadPoolExecutor',
          'java.util.concurrent.Executors.newCachedThreadPool',
        ],
      },
    );

    expect(lines(file)).toEqual([
      '4 UnboundedThreadPool Pools.start.newCachedThreadPool',
      '5 UnboundedThreadPool Pools.start.newCachedThreadPool',
      '6 UnboundedThreadPool Pools.start.ThreadPoolExecutor',
      '7 UnboundedThreadPool Pools.start.newCachedThreadPool',
    ]);
  });

  it('leaves a pool without a maximum size argument alone and names a call without scopes', () => {
    const imports = ['java.util.concurrent.*'];
    const short = source([{ name: 'ThreadPoolExecutor', arguments: [{ text: '1' }] }], {
      imports,
    });
    const unscoped = source([{ name: 'newCachedThreadPool', receiver: 'Executors' }], { imports });

    expect(lines(short)).toEqual([]);
    expect(lines({ ...unscoped, scopes: undefined })).toEqual([
      '4 UnboundedThreadPool newCachedThreadPool',
    ]);
  });

  it('resolves star imports and leaves bounded pools, other types and tests alone', () => {
    const bounded = [
      { name: 'newFixedThreadPool', receiver: 'Executors' },
      { name: 'ThreadPoolExecutor', arguments: [{ text: '1' }, { text: '4' }] },
      { name: 'newCachedThreadPool', receiver: 'Pools' },
      { name: 'newCachedThreadPool' },
      { name: 'newCachedThreadPool', receiver: 'Executors' },
    ];

    expect(lines(source(bounded, { imports: ['java.util.concurrent.*'] }))).toEqual([
      '8 UnboundedThreadPool Pools.start.newCachedThreadPool',
    ]);
    expect(lines(source(bounded.slice(0, 4), { imports: ['java.util.concurrent.*'] }))).toEqual([]);
    expect(lines(source(bounded))).toEqual([]);
    expect(
      lines(source([{ name: 'newCachedThreadPool', receiver: 'Executors' }], { test: true })),
    ).toEqual([]);
  });
});
