import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { stringValue } from '../../../../analysis/constant-resolution.mts';
import { callName, memberName, unwrapped } from '../../../../security/security-values.mts';

type MaybeNode = TSESTree.Node | undefined;
export const VALUE = 'value';
export const ONE_OF = 'one-of';
export const NULL = 'null';
export const NOT_NULL = 'not-null';
export type Fact = {
  readonly column: string;
  readonly kind: typeof VALUE | typeof ONE_OF | typeof NULL | typeof NOT_NULL;
  readonly texts: readonly string[];
};
export type Tables = {
  readonly textOf: (node: TSESTree.Node) => string;
  readonly resolve: (node: TSESTree.Node) => TSESTree.Node;
  readonly wanted: string | undefined;
  readonly known: readonly (string | undefined)[];
};
export type Column = { readonly owner: string | undefined; readonly name: string | undefined };

const NO_VALUE_CALLS = new Set<string | undefined>([
  'all',
  'any',
  'arrayoverlap',
  'between',
  'col',
  'column',
  'ilike',
  'in',
  'isnull',
  'lessthan',
  'lessthanorequal',
  'like',
  'morethan',
  'morethanorequal',
  'not',
  'or',
  'raw',
  'ref',
  'some',
]);
const SEVERAL_TEXT = /\b(?:all|any|some)\b/iu;
const COLUMN_TEXT = /^(?:(?<owner>[\w.]+)\.)?(?<name>\w+)$/u;
const WORD_START = /_+(?<first>[a-z\d])/giu;

export function columnKey(name: string): string {
  return name.replaceAll(WORD_START, (_, first: string) => first.toUpperCase());
}

export function columnOf({ textOf }: Tables, node: MaybeNode): Column | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    const found = COLUMN_TEXT.exec(text)?.groups;
    return found && { owner: found['owner'], name: found['name'] };
  }
  return target?.type === AST_NODE_TYPES.MemberExpression
    ? { owner: textOf(unwrapped(target.object)), name: memberName(target) }
    : undefined;
}

export function isOwnedBy(owner: string | undefined, wanted: string | undefined): boolean {
  return owner === undefined || wanted === undefined || owner === wanted;
}

export function ownColumn(tables: Tables, node: MaybeNode): string | undefined {
  const column = columnOf(tables, node);
  return column?.name !== undefined && isOwnedBy(column.owner, tables.wanted)
    ? columnKey(column.name)
    : undefined;
}

function isOpenColumn({ textOf, known }: Tables, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression && known.includes(textOf(unwrapped(node.object)))
  );
}

function valueParts(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return NO_VALUE_CALLS.has(callName(node)?.toLowerCase()) ? undefined : node.arguments;
  }
  if (node.type !== AST_NODE_TYPES.TaggedTemplateExpression) {
    return [];
  }
  const { quasis, expressions } = node.quasi;
  return quasis.some(({ value }) => SEVERAL_TEXT.test(value.raw)) ? undefined : expressions;
}

export function isValue(tables: Tables, node: MaybeNode): boolean {
  const target = node && unwrapped(tables.resolve(node));
  if (target === undefined || target.type === AST_NODE_TYPES.ArrayExpression) {
    return false;
  }
  const pending: TSESTree.Node[] = [target];
  for (const current of pending) {
    const parts = isOpenColumn(tables, current) ? undefined : valueParts(current);
    if (parts === undefined) {
      return false;
    }
    const resolved = parts.map((part) => unwrapped(tables.resolve(part)));
    appendAll(
      pending,
      resolved.filter((part) => !pending.includes(part)),
    );
  }
  return true;
}

export function valueTexts({ resolve }: Tables, node: MaybeNode): string[] {
  const target = node && unwrapped(resolve(node));
  const text = stringValue(target);
  if (text !== undefined) {
    return [text];
  }
  return target?.type === AST_NODE_TYPES.Literal &&
    (typeof target.value === 'boolean' || typeof target.value === 'number')
    ? [String(target.value)]
    : [];
}

export function valueFact(tables: Tables, column: MaybeNode, value: MaybeNode): Fact[] {
  const name = ownColumn(tables, column);
  return name !== undefined && isValue(tables, value)
    ? [{ column: name, kind: VALUE, texts: valueTexts(tables, value) }]
    : [];
}
