import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { stringValue } from '../../../../analysis/constant-resolution.mts';
import { callName, memberName, unwrapped } from '../../../../security/security-values.mts';
import type { FileContext } from '../../../../typed/node-views.mts';

type MaybeNode = TSESTree.Node | undefined;
export const VALUE = 'value';
export const ONE_OF = 'one-of';
export const NULL = 'null';
export const NOT_NULL = 'not-null';
export const NONE_OF = 'none-of';
export type Fact = {
  readonly column: string;
  readonly kind: typeof VALUE | typeof ONE_OF | typeof NULL | typeof NOT_NULL | typeof NONE_OF;
  readonly texts: readonly string[];
};
export type Column = { readonly owner: string | undefined; readonly name: string | undefined };
export type Passed = {
  readonly label: string;
  readonly column: Column | undefined;
  readonly isValue: boolean;
  readonly texts: readonly string[];
};
export type Tables = {
  readonly module: FileContext | undefined;
  readonly passed: ReadonlyMap<string, Passed>;
  readonly depth: number;
  readonly textOf: (node: TSESTree.Node) => string;
  readonly resolve: (node: TSESTree.Node) => TSESTree.Node;
  readonly wanted: string | undefined;
  readonly known: readonly (string | undefined)[];
};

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

function passedAs({ passed }: Tables, node: MaybeNode): Passed | undefined {
  return node?.type === AST_NODE_TYPES.Identifier ? passed.get(node.name) : undefined;
}

export function columnOf(tables: Tables, node: MaybeNode): Column | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    const found = COLUMN_TEXT.exec(text)?.groups;
    return found && { owner: found['owner'], name: found['name'] };
  }
  return target?.type === AST_NODE_TYPES.MemberExpression
    ? { owner: tables.textOf(unwrapped(target.object)), name: memberName(target) }
    : passedAs(tables, target)?.column;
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

function isOpen(tables: Tables, node: TSESTree.Node): boolean {
  const owner = node.type === AST_NODE_TYPES.MemberExpression ? unwrapped(node.object) : undefined;
  return (
    passedAs(tables, owner ?? node)?.isValue === false ||
    (owner !== undefined && tables.known.includes(tables.textOf(owner)))
  );
}

function valueParts(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return NO_VALUE_CALLS.has(callName(node)?.toLowerCase()) ? undefined : node.arguments;
  }
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return node.properties.flatMap((property) =>
      property.type === AST_NODE_TYPES.Property ? [property.value] : [],
    );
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
    const parts = isOpen(tables, current) ? undefined : valueParts(current);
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

function literalText(node: MaybeNode): string | undefined {
  return node?.type === AST_NODE_TYPES.Literal &&
    (typeof node.value === 'boolean' || typeof node.value === 'number')
    ? String(node.value)
    : stringValue(node);
}

export function valueTexts(tables: Tables, node: MaybeNode): readonly string[] {
  const target = node && unwrapped(tables.resolve(node));
  const text = literalText(target);
  return text === undefined ? (passedAs(tables, target)?.texts ?? []) : [text];
}

export function valueFact(tables: Tables, column: MaybeNode, value: MaybeNode): Fact[] {
  const name = ownColumn(tables, column);
  return name !== undefined && isValue(tables, value)
    ? [{ column: name, kind: VALUE, texts: valueTexts(tables, value) }]
    : [];
}
