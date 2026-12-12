import { describe, expect, it } from 'vitest';
import {
  chainOf,
  depthFirst,
  expandsFully,
  foldTree,
  objectChildren,
  parentDirectory,
  preOrder,
  whileHolds,
} from './traversal.mts';
import { parseJson } from './values/readers.mts';

type Named = { name: string; children?: Named[] };
type Link = { parent: Link | undefined; value: number };
type Deep = { children: Deep[] };

describe('iterative tree traversal', () => {
  it('visits children before the next sibling in their original order', () => {
    const leaf: Named = { name: 'leaf' };
    const tree: Named = {
      name: 'root',
      children: [{ name: 'first', children: [leaf] }, { name: 'last' }],
    };
    const visited = [...depthFirst(tree, (node) => node.children ?? [])];
    const listed = preOrder(tree, (node) => node.children ?? []);
    expect([visited, listed].map((nodes) => nodes.map((node) => node.name))).toEqual([
      ['root', 'first', 'leaf', 'last'],
      ['root', 'first', 'leaf', 'last'],
    ]);
  });

  it('handles a parent chain deeper than the JavaScript call stack', () => {
    const values = Array.from({ length: 20_000 }, (_, index) => index);
    const root = values.reduceRight<Link | undefined>(
      (parent, value) => ({ parent, value }),
      undefined,
    );
    expect(chainOf(root, (node: Link) => node.parent).map((node) => node.value)).toEqual(values);
  });

  it('does not ask for the successor of an absent root', () => {
    expect(
      chainOf(undefined, () => {
        throw new Error('unexpected successor');
      }),
    ).toEqual([]);
  });

  it('repeats over one value until its condition stops holding', () => {
    const counter = { count: 0 };
    for (const current of whileHolds(counter, ({ count }) => count < 3)) {
      current.count += 1;
    }
    expect(counter).toEqual({ count: 3 });
  });

  it('folds children before their parent and passes each child the context its parent gives it', () => {
    const tree: Named = {
      name: 'root',
      children: [{ name: 'a', children: [{ name: 'b' }] }, { name: 'c' }],
    };
    const folded = foldTree(tree, 0, {
      expand: (node, depth) =>
        (node.children ?? []).map((child): [Named, number] => [child, depth + 1]),
      combine: (node, depth, children) => `${node.name}${String(depth)}(${children.join(',')})`,
    });
    expect(folded).toBe('root0(a1(b2()),c1())');
  });

  it('folds a tree deeper than the JavaScript call stack', () => {
    const deep = Array.from({ length: 20_000 }).reduce<Deep>((child) => ({ children: [child] }), {
      children: [],
    });
    const depth = foldTree<Deep, undefined, number>(deep, undefined, {
      expand: (node) => node.children.map((child): [typeof child, undefined] => [child, undefined]),
      combine: (_node, _context, children) => 1 + (children[0] ?? 0),
    });
    expect(depth).toBe(20_001);
  });

  it('holds only when every node it reaches can be expanded', () => {
    const tree: Record<string, string[]> = { a: ['b', 'c'], b: [], c: ['d'], d: [] };

    expect(expandsFully('a', (node) => tree[node])).toBe(true);
    expect(expandsFully('a', (node) => (node === 'd' ? undefined : tree[node]))).toBe(false);
  });
});

describe('parentDirectory', () => {
  it('walks up to the file system root and stops there', () => {
    expect(chainOf('/a/b', parentDirectory)).toEqual(['/a/b', '/a', '/']);
  });
});

describe('objectChildren', () => {
  it('lists the objects held by a node or its lists, without its parent', () => {
    const parent = { kind: 'parent' };
    const first = { kind: 'first' };
    const second = { kind: 'second' };
    const third = { kind: 'third' };

    expect(
      objectChildren({
        parent,
        name: 'x',
        count: 1,
        nothing: parseJson('null'),
        one: first,
        many: [second, 2, third],
      }),
    ).toEqual([first, second, third]);
  });

  it.each([undefined, parseJson('null'), 'text', 3])(
    'lists nothing for the non-object %j',
    (node) => {
      expect(objectChildren(node)).toEqual([]);
    },
  );
});
