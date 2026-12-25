import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../../../analysis/constant-resolution.mts';
import { callName, memberName, unwrapped } from '../../../../security/security-values.mts';

export type MaybeNode = TSESTree.Node | undefined;
export const VALUE = 'value';
export const LISTED = 'listed';
export const NULL = 'null';
export const SET = 'set';
export type Fact = {
  readonly column: string;
  readonly kind: typeof VALUE | typeof LISTED | typeof NULL | typeof SET;
  readonly texts: readonly string[];
};
export type Tables = {
  readonly textOf: (node: TSESTree.Node) => string;
  readonly resolve: (node: TSESTree.Node) => TSESTree.Node;
  readonly wanted: string | undefined;
  readonly known: readonly (string | undefined)[];
};
export type Column = { readonly owner: string | undefined; readonly name: string | undefined };

const COLUMN_CALLS = new Set<string | undefined>(['ref', 'col', 'column', 'raw']);
const LIST_OPERATORS = new Set<string | undefined>([
  'Any',
  'ArrayOverlap',
  'Between',
  'ILike',
  'In',
  'IsNull',
  'LessThan',
  'LessThanOrEqual',
  'Like',
  'MoreThan',
  'MoreThanOrEqual',
  'Not',
  'Or',
  'Raw',
]);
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

export function isValue({ textOf, known }: Tables, node: MaybeNode): boolean {
  const target = unwrapped(node);
  if (target === undefined || target.type === AST_NODE_TYPES.ArrayExpression) {
    return false;
  }
  if (target.type === AST_NODE_TYPES.CallExpression) {
    const name = callName(target);
    return !(COLUMN_CALLS.has(name) || LIST_OPERATORS.has(name));
  }
  return !(
    target.type === AST_NODE_TYPES.MemberExpression &&
    known.includes(textOf(unwrapped(target.object)))
  );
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
