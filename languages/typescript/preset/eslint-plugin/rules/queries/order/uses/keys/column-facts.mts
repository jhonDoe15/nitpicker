import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import { stringValue } from '../../../../analysis/constant-resolution.mts';
import { callName, memberName, unwrapped } from '../../../../security/security-values.mts';
import type { PickBranch } from './branches.mts';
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
  readonly isOptional: boolean;
  readonly texts: readonly string[];
};
export type Part = { readonly tables: Tables; readonly node: TSESTree.Node };
export type Tables = {
  readonly module: FileContext | undefined;
  readonly passed: ReadonlyMap<string, Passed>;
  readonly depth: number;
  readonly pick: PickBranch;
  readonly taken: (node: TSESTree.Node) => Column | undefined;
  readonly labelOf: (node: TSESTree.Node) => string;
  readonly called: (tables: Tables, call: TSESTree.CallExpression) => Part | undefined;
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

function takenColumn({ wanted, taken }: Tables, node: MaybeNode): Column | undefined {
  return wanted === undefined || node === undefined ? undefined : taken(node);
}

export function columnOf(tables: Tables, node: MaybeNode): Column | undefined {
  const target = unwrapped(node);
  const text = stringValue(target);
  if (text !== undefined) {
    const found = COLUMN_TEXT.exec(text)?.groups;
    return found && { owner: found['owner'], name: found['name'] };
  }
  return target?.type === AST_NODE_TYPES.MemberExpression
    ? { owner: tables.labelOf(unwrapped(target.object)), name: memberName(target) }
    : (passedAs(tables, target)?.column ?? takenColumn(tables, target));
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

function isOpenTaken({ taken, known }: Tables, node: TSESTree.Node): boolean {
  const column = taken(node);
  return column !== undefined && known.includes(column.owner);
}

function isOpen(tables: Tables, node: TSESTree.Node): boolean {
  const isMember = node.type === AST_NODE_TYPES.MemberExpression;
  const names = isMember ? [node, unwrapped(node.object)] : [node];
  return (
    isOpenTaken(tables, node) ||
    names
      .filter((name) => isMember || name.type === AST_NODE_TYPES.Identifier)
      .some(
        (name) =>
          passedAs(tables, name)?.isValue === false || tables.known.includes(tables.labelOf(name)),
      )
  );
}

function calledPart(tables: Tables, node: TSESTree.Node): Part | undefined {
  return node.type === AST_NODE_TYPES.CallExpression &&
    !NO_VALUE_CALLS.has(callName(node)?.toLowerCase())
    ? tables.called(tables, node)
    : undefined;
}

function waysOf(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node.type === AST_NODE_TYPES.LogicalExpression ? [node.left, node.right] : [];
}

function listedNodes(node: TSESTree.Node): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return node.properties.map((property) =>
      property.type === AST_NODE_TYPES.Property ? property.value : property.argument,
    );
  }
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return node.elements.filter((element) => element !== null);
  }
  if (node.type === AST_NODE_TYPES.SpreadElement) {
    return [node.argument];
  }
  return node.type === AST_NODE_TYPES.MemberExpression &&
    node.object.type === AST_NODE_TYPES.MemberExpression
    ? [node.object]
    : waysOf(node);
}

function innerNodes(node: TSESTree.Node): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return NO_VALUE_CALLS.has(callName(node)?.toLowerCase()) ? undefined : node.arguments;
  }
  if (node.type !== AST_NODE_TYPES.TaggedTemplateExpression) {
    return listedNodes(node);
  }
  const { quasis, expressions } = node.quasi;
  return quasis.some(({ value }) => SEVERAL_TEXT.test(value.raw)) ? undefined : expressions;
}

function innerParts({ tables, node }: Part): readonly Part[] | undefined {
  const target = unwrapped(tables.resolve(node));
  if (isOpen(tables, unwrapped(node)) || isOpen(tables, target)) {
    return undefined;
  }
  const written = innerNodes(target)?.map((inner) => ({ tables, node: inner }));
  const returned = calledPart(tables, target);
  return returned === undefined ? written : written && [...written, returned];
}

export function isClosed(parts: readonly Part[]): boolean {
  const pending = [...parts];
  for (const part of pending) {
    const inner = innerParts(part);
    if (inner === undefined) {
      return false;
    }
    appendAll(
      pending,
      inner.filter(
        ({ tables, node }) => !pending.some((seen) => seen.node === node && seen.tables === tables),
      ),
    );
  }
  return true;
}

function isArray(part: Part): boolean {
  const pending = [part];
  for (const { tables, node } of pending) {
    const target = unwrapped(tables.resolve(node));
    const returned = calledPart(tables, target);
    if (returned === undefined) {
      return target.type === AST_NODE_TYPES.ArrayExpression;
    }
    pending.push(returned);
  }
  return false;
}

export function isValue(tables: Tables, node: MaybeNode): boolean {
  const part = node && { tables, node };
  return part !== undefined && !isArray(part) && isClosed([part]);
}

function isNothing(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined') ||
    (node.type === AST_NODE_TYPES.Literal && node.raw === 'null')
  );
}

function wayParts({ tables, node }: Part): readonly Part[] {
  const returned = calledPart(tables, node);
  return returned === undefined ? waysOf(node).map((way) => ({ tables, node: way })) : [returned];
}

export function isOptional(tables: Tables, node: TSESTree.Node): boolean {
  const pending: Part[] = [{ tables, node }];
  for (const part of pending) {
    const target = unwrapped(part.tables.resolve(part.node));
    if (isNothing(target) || passedAs(part.tables, target)?.isOptional === true) {
      return true;
    }
    appendAll(pending, wayParts({ tables: part.tables, node: target }));
  }
  return false;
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
