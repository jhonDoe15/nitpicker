import { describe, expect, it } from 'vitest';
import { make } from '../../near-duplicates/tree/nodes.mts';
import type { TreeNode } from '../../near-duplicates/tree/tree-types.mts';
import { shorterConditions } from './condition-sites.mts';
import { isUnboxingGuard } from './unboxing.mts';
import type { Leaf } from '../../logic/typed/skeleton-types.mts';
import type { Term } from '../../logic/typed/term-types.mts';

const JAVA = { isPython: false, kotlin: false, references: false };

function name(value: string, text?: string): TreeNode {
  return make('name', [], {
    binding: 'bound',
    value,
    ...(text === undefined ? {} : { text }),
  });
}

function binary(value: string, left: TreeNode, right: TreeNode, text?: string): TreeNode {
  return make('binary', [left, right], { value, ...(text === undefined ? {} : { text }) });
}

function above(operand: TreeNode): TreeNode {
  const zero = make('literal', [], { literal: 'number', value: '0' });
  return binary('>', operand, zero, `${String(operand.value)} > 0`);
}

function absorbed(text?: string): TreeNode {
  const other = above(name('b'));
  const negated = make('unary', [above(name('a'))], { value: '!' });
  return binary('||', above(name('a')), binary('&&', negated, other), text);
}

function found(condition: TreeNode, scope = JAVA): string[] {
  const tree = make('function', [make('if', [condition])]);
  return shorterConditions(tree, scope).map(
    ({ condition: source, form }) => `${source} -> ${form}`,
  );
}

describe('the source a shorter condition is shown with', () => {
  it('renders a condition that has no source text', () => {
    expect(found(absorbed())).toEqual(['a > 0 || !(a > 0) && b > 0 -> a > 0 || b > 0']);
  });

  it('writes a name without source text by its name', () => {
    const negated = make('unary', [name('a')], { value: '!' });
    const condition = binary('||', name('a'), binary('&&', negated, name('b')));

    expect(found(condition)).toEqual(['a || !a && b -> a || b']);
  });

  it('renders a condition whose source was cut', () => {
    const cut = `${'a'.repeat(60)}...`;

    expect(found(absorbed(cut))).toEqual(['a > 0 || !(a > 0) && b > 0 -> a > 0 || b > 0']);
  });

  it('keeps silent about an operand it has no source for', () => {
    const silent = make('member', [name('o')], { value: 'ready' });

    expect(found(binary('||', silent, binary('&&', silent, name('b'))))).toEqual([]);
  });

  it('keeps silent about a condition it cannot read', () => {
    const opaque = make('expression', [], { value: 'spread: x' });

    expect(found(binary('||', opaque, name('b')))).toEqual([]);
  });

  it('writes Python operators for Python', () => {
    expect(found(absorbed(), { ...JAVA, isPython: true })).toEqual([
      'a > 0 or not (a > 0) and b > 0 -> a > 0 or b > 0',
    ]);
  });
});

describe('a null check that guards unboxing', () => {
  const nameTerm: Term = { kind: 'name', value: 'bound:x', children: [], range: undefined };
  const literal = (value: string | undefined): Term => ({
    kind: 'literal',
    value,
    children: [],
    range: undefined,
  });
  const leaf = (operator: string, value: string | undefined): Leaf => ({
    op: 'leaf',
    term: {
      kind: 'binary',
      value: operator,
      children: [nameTerm, literal(value)],
      range: undefined,
    },
    text: 'x',
  });

  it('counts a comparison with a literal that has no value', () => {
    const check = leaf('!==', 'null');

    expect(isUnboxingGuard(check, [check, leaf('>', undefined)])).toBe(true);
  });
});
