import { describe, expect, it } from 'vitest';
import { javascriptUnits } from '../../near-duplicates/test-support/javascript.mts';
import { rebuild } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import type { FactUnit } from '../facts/typed/fact-types.mts';
import { nearDuplicateFindings } from './near-duplicates.mts';

function reader(name: string, source: string): string {
  return `function ${name}(request) {
  const rows = ${source}.select(request.filter, request.limit);
  const visible = rows.filter((row) => row.visible && !row.archived);
  audit.record(visible.length, request.user);
  return visible.map((row) => ({ id: row.id, total: row.total, owner: row.owner }));
}`;
}

function qualified(tree: TreeNode, spelled: Readonly<Record<string, string>>): TreeNode {
  return rebuild(tree, (node: TreeNode, children: TreeNode[]) => {
    const value = node.kind === 'name' ? spelled[node.value ?? ''] : undefined;
    return value === undefined
      ? { ...node, children }
      : { ...node, children, value, text: 'Store' };
  });
}

function messages(spelled: Readonly<Record<string, string>>): string[] {
  const source = `${reader('first', 'Left')}\n${reader('second', 'Right')}`;
  const units: FactUnit[] = javascriptUnits(source).map(({ file, name, start, end, tree }) => ({
    file,
    name,
    start,
    end,
    tokens: 10,
    final: false,
    tree: qualified(tree, spelled),
  }));
  return nearDuplicateFindings(units, { analyzerName: 'reuse', isExcepted: () => false }).map(
    ({ message }) => String(/apart from [^)]*\)/u.exec(message)?.[0]),
  );
}

describe('the values two near-duplicates differ in', () => {
  it.each([
    ['packages', 'app.old.Store', 'app.new.Store', 'old.Store / new.Store'],
    ['nothing they share', 'Store', 'Other', 'Store / Other'],
    ['more of the longer name', 'app.Store', 'app.Store.Cache', 'Store / Store.Cache'],
  ])('shortens names spelled alike that differ in %s', (_name, left, right, difference) => {
    expect(messages({ Left: left, Right: right })).toEqual([
      `apart from 1 value (${difference.split(' / ').toReversed().join(' / ')})`,
    ]);
  });
});
