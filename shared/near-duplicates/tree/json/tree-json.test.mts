import { describe, expect, it, vi } from 'vitest';
import { treeJson } from './tree-json.mts';
import type { TreeNode } from '../tree-types.mts';

const DEPTH = 20_000;
const leaf: TreeNode = { kind: 'name', value: 'a "b"', children: [] };
const sum = (left: TreeNode): TreeNode => ({ kind: 'binary', value: '+', children: [left, leaf] });

describe('the JSON of a tree', () => {
  it('is the same when it is written node by node', () => {
    const tree = sum(sum(leaf));
    const plain = JSON.stringify(tree);
    vi.spyOn(JSON, 'stringify').mockImplementationOnce(() => {
      throw new RangeError('Maximum call stack size exceeded');
    });
    const written: unknown = JSON.parse(treeJson(tree));
    vi.restoreAllMocks();
    expect(written).toEqual(JSON.parse(plain));
  });

  it('holds every node of a tree that nests thousands deep', () => {
    const deep = Array.from({ length: DEPTH }).reduce<TreeNode>(sum, leaf);
    expect(treeJson(deep).split('"binary"')).toHaveLength(DEPTH + 1);
  });

  it('is not made up for a tree that cannot be written', () => {
    const broken = vi.spyOn(JSON, 'stringify').mockImplementationOnce(() => {
      throw new TypeError('no JSON');
    });
    expect(() => treeJson(leaf)).toThrow('no JSON');
    broken.mockRestore();
  });
});
