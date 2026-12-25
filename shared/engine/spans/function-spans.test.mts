import path from 'node:path';
import { describe, expect, it } from 'vitest';
import { writeFiles } from '../../../core/diff/git/test-support/fixture-files.mts';
import { useGitFixtures } from '../../../core/diff/git/test-support/git-repository.mts';
import { languageSpanCommands } from '../../../core/languages/descriptors.mts';
import { engineEnvironment } from '../engine-environment.config.mts';
import { findEngine } from '../engine-binary.mts';
import { functionSpans, outermostSpan } from './function-spans.mts';

const { temporaryRoot } = useGitFixtures();
const FILES = {
  'src/cart.ts':
    'export function total(prices: number[]) {\n  return prices.reduce((sum, price) => {\n    return sum + price;\n  }, 0);\n}\n',
  'src/shop/Cart.java':
    'package shop;\n\nclass Cart {\n  int total(int price) {\n    return price;\n  }\n}\n',
  'src/cart.rs': 'pub fn total(price: u32) -> u32 {\n    price\n}\n',
  'src/cart.rb': 'def total(price)\n  price\nend\n',
};

function spansWith(environment: Readonly<Record<string, string | undefined>>) {
  const root = temporaryRoot('nitpicker-function-spans-');
  writeFiles(root, FILES);
  return functionSpans(Object.keys(FILES), { root, environment, commands: languageSpanCommands() });
}

describe.skipIf(findEngine(engineEnvironment()) === undefined)('functionSpans', () => {
  it('finds the functions of TypeScript, Java and Rust files and leaves other files out', () => {
    const spans = spansWith(engineEnvironment());

    expect([...spans.keys()].toSorted()).toEqual([
      'src/cart.rs',
      'src/cart.ts',
      'src/shop/Cart.java',
    ]);
    expect(outermostSpan(spans.get('src/cart.ts') ?? [], 3)).toEqual({
      name: 'total',
      startLine: 1,
      endLine: 5,
    });
    expect(outermostSpan(spans.get('src/shop/Cart.java') ?? [], 5)).toEqual({
      name: 'Cart.total',
      startLine: 4,
      endLine: 6,
    });
    expect(outermostSpan(spans.get('src/cart.rs') ?? [], 2)).toEqual({
      name: 'total',
      startLine: 1,
      endLine: 3,
    });
  });
});

describe('functionSpans without a working engine', () => {
  it.each([
    ['is turned off', 'off'],
    ['is missing', path.join('no', 'such', 'engine')],
    ['fails', '/bin/false'],
    ['writes nothing', '/bin/true'],
  ])('finds none when the engine %s', (_, engine) => {
    expect(spansWith({ NITPICKER_ENGINE: engine }).size).toBe(0);
  });
});

describe('functionSpans of a language that reads its own files', () => {
  const request = { root: '.', environment: {} };

  it('hands the reader the files with its extensions', () => {
    const read = ({ files }: { readonly files: readonly string[] }) =>
      files.map((file) => ({ file, name: 'total', start: 1, end: 3 }));

    expect([
      ...functionSpans(['a.go', 'b.ts'], {
        ...request,
        commands: [{ extensions: ['.go'], read }],
      }),
    ]).toEqual([['a.go', [{ name: 'total', startLine: 1, endLine: 3 }]]]);
  });

  it('finds none when the reader fails', () => {
    const read = () => {
      throw new Error('no grammar');
    };

    expect(
      functionSpans(['a.go'], { ...request, commands: [{ extensions: ['.go'], read }] }).size,
    ).toBe(0);
  });
});

describe('outermostSpan', () => {
  const outer = { name: 'outer', startLine: 2, endLine: 9 };
  const inner = { name: 'inner', startLine: 2, endLine: 5 };

  it('takes the widest function that holds the line', () => {
    expect(outermostSpan([inner, outer], 4)).toBe(outer);
  });

  it('finds none for a line outside every function', () => {
    expect(outermostSpan([inner, outer], 10)).toBeUndefined();
  });
});
