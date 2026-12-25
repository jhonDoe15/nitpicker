import type { TSESTree } from '@typescript-eslint/utils';

type Expected = { readonly messageId: string; readonly data?: Record<string, string> };
type Place = Pick<TSESTree.Position, 'column' | 'line'>;
type Silent = { readonly name: string; readonly filename: string; readonly code: string };
type Reported = Silent & { readonly errors: (Expected & Partial<Place>)[] };

const MARK = '«';
const filename = '/repo/src/main/features/orders/orders.ts';

function placeOf(code: string, index: number): Place {
  const before = code.slice(0, index);
  return { line: before.split('\n').length, column: index - before.lastIndexOf('\n') };
}

function places(marked: string): Place[] {
  return marked
    .split(MARK)
    .slice(0, -1)
    .map((_, index, parts) => {
      const plain = parts.slice(0, index + 1).join('');
      return placeOf(plain, plain.length);
    });
}

export function reported(name: string, marked: string, ...expected: readonly Expected[]): Reported {
  const found = places(marked);
  if (found.length !== expected.length) {
    throw new Error(`${name}: ${String(found.length)} marks for ${String(expected.length)} errors`);
  }
  const code = marked.replaceAll(MARK, '');
  return {
    name,
    filename,
    code,
    errors: expected.map((error, index) => ({ ...error, ...found[index] })),
  };
}

export function silent(name: string, code: string): Silent {
  return { name, filename, code };
}

export function lookup(name: string, method: string, key: string): Expected {
  return { messageId: 'lookupInLoop', data: { name, method, key } };
}
export function group(name: string, key: string): Expected {
  return { messageId: 'groupInLoop', data: { name, key } };
}
export function scan(name: string, method: string, value: string): Expected {
  return { messageId: 'scanInLoop', data: { name, method, value } };
}
export function listAsMap(name: string, key: string): Expected {
  return { messageId: 'listAsMap', data: { name, key } };
}
export function nestedLookup(name: string, key: string): Expected {
  return { messageId: 'nestedLookup', data: { name, key } };
}
