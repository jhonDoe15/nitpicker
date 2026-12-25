import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../../../shared/lists/lists.mts';
import {
  constantNumber,
  referencesOf,
  resolveConstant,
} from '../../../../analysis/constant-resolution.mts';
import { memberName, unwrapped, type Context } from '../../../../security/security-values.mts';
import { endsInExit } from '../../../../transactions/exclusive-branches.mts';
import { ancestorsOf } from '../../../../analysis/ancestry/ancestry.mts';

type MaybeNode = TSESTree.Node | undefined;
type Amount = { readonly base: string; readonly offset: number };
export type Cap = { readonly limit: Amount; readonly end: number };
type Known = { readonly test: TSESTree.Node; readonly isTrue: boolean };
type Subject = { readonly rows: TSESTree.Node; readonly cap: Cap };
type Bound = { readonly most: number } | { readonly isNot: true };

const COUNTS = new Set<string | undefined>(['length', 'rowCount']);
const LIMIT = /\blimit\s+(?<size>\d+)[\s;]*[`'"]$/iu;
const DISTINCT_ON = /\bdistinct\s+on\b/iu;
const NAMED = new Set<string>([AST_NODE_TYPES.Identifier, AST_NODE_TYPES.MemberExpression]);
const TURNED = new Map([
  ['<', '>'],
  ['<=', '>='],
  ['>', '<'],
  ['>=', '<='],
]);
const WHEN_TRUE = new Map<string, Bound>([
  ['<', { most: -1 }],
  ['<=', { most: 0 }],
  ['==', { most: 0 }],
  ['===', { most: 0 }],
  ['!=', { isNot: true }],
  ['!==', { isNot: true }],
]);
const WHEN_FALSE = new Map<string, Bound>([
  ['>', { most: 0 }],
  ['>=', { most: -1 }],
  ['!=', { most: 0 }],
  ['!==', { most: 0 }],
  ['==', { isNot: true }],
  ['===', { isNot: true }],
]);

function lastChange(context: Context, node: TSESTree.Node): number {
  const references =
    node.type === AST_NODE_TYPES.Identifier ? referencesOf(context, node, node.name) : [];
  const changes = references
    .filter((reference) => reference.isWrite() && reference.init !== true)
    .map(({ identifier }) => identifier.range[0]);
  return changes
    .filter((position) => position < node.range[0])
    .reduce((latest, position) => Math.max(latest, position), 0);
}

function baseOf(context: Context, node: TSESTree.Node): string {
  const target = unwrapped(resolveConstant(context, node));
  return NAMED.has(target.type)
    ? `${context.sourceCode.getText(target)}@${String(lastChange(context, target))}`
    : String(target.range[0]);
}

function amountOf(context: Context, node: TSESTree.Node): Amount {
  const value = constantNumber(context, node);
  if (value !== undefined) {
    return { base: '', offset: value };
  }
  const target = unwrapped(resolveConstant(context, node));
  const added =
    target.type === AST_NODE_TYPES.BinaryExpression && target.operator === '+'
      ? constantNumber(context, target.right)
      : undefined;
  return target.type === AST_NODE_TYPES.BinaryExpression && added !== undefined
    ? { base: baseOf(context, target.left), offset: added }
    : { base: baseOf(context, target), offset: 0 };
}

export function capOf(context: Context, limit: MaybeNode): Cap | undefined {
  return limit && { limit: amountOf(context, limit), end: limit.range[1] };
}

export function capOfText(text: TSESTree.Node, source: string): Cap | undefined {
  const size = DISTINCT_ON.test(source) ? undefined : LIMIT.exec(source)?.groups?.['size'];
  return size === undefined
    ? undefined
    : { limit: { base: '', offset: Number(size) }, end: text.range[1] };
}

export function asksForNone(cap: Cap | undefined): boolean {
  return cap?.limit.base === '' && cap.limit.offset === 0;
}

function isSame(context: Context, rows: TSESTree.Node, node: TSESTree.Node): boolean {
  if (node.type === AST_NODE_TYPES.Identifier) {
    return (
      referencesOf(context, rows, node.name).some(({ identifier }) => identifier === node) &&
      context.sourceCode.getText(rows) === node.name
    );
  }
  return context.sourceCode.getText(rows) === context.sourceCode.getText(node);
}

function isCountOf(context: Context, { rows, cap }: Subject, node: TSESTree.Node): boolean {
  const target = unwrapped(resolveConstant(context, node));
  return (
    target.type === AST_NODE_TYPES.MemberExpression &&
    COUNTS.has(memberName(target)) &&
    target.range[0] > cap.end &&
    isSame(context, rows, unwrapped(target.object))
  );
}

type Comparison = { readonly operator: string; readonly size: TSESTree.Node };

function comparisonOf(
  context: Context,
  subject: Subject,
  test: TSESTree.Node,
): Comparison | undefined {
  if (test.type !== AST_NODE_TYPES.BinaryExpression) {
    return undefined;
  }
  const { left, operator, right } = test;
  if (isCountOf(context, subject, left)) {
    return { operator, size: right };
  }
  return isCountOf(context, subject, right)
    ? { operator: TURNED.get(operator) ?? operator, size: left }
    : undefined;
}

function staysBelow(context: Context, subject: Subject, { test, isTrue }: Known): boolean {
  const compared = comparisonOf(context, subject, test);
  const bound = (isTrue ? WHEN_TRUE : WHEN_FALSE).get(compared?.operator ?? '');
  if (compared === undefined || bound === undefined) {
    return false;
  }
  const { base, offset } = amountOf(context, compared.size);
  const { limit } = subject.cap;
  return (
    base === limit.base &&
    ('most' in bound ? offset + bound.most < limit.offset : offset === limit.offset)
  );
}

function partsOf(context: Context, { test, isTrue }: Known): readonly Known[] {
  if (test.type === AST_NODE_TYPES.UnaryExpression && test.operator === '!') {
    return [{ test: test.argument, isTrue: !isTrue }];
  }
  if (test.type === AST_NODE_TYPES.LogicalExpression && test.operator === (isTrue ? '&&' : '||')) {
    return [
      { test: test.left, isTrue },
      { test: test.right, isTrue },
    ];
  }
  const value = resolveConstant(context, test);
  return value === test ? [] : [{ test: value, isTrue }];
}

function knownAfter({ test, consequent, alternate }: TSESTree.IfStatement): Known | undefined {
  if (endsInExit(consequent)) {
    return { test, isTrue: false };
  }
  return endsInExit(alternate ?? undefined) ? { test, isTrue: true } : undefined;
}

function afterStatement(statement: TSESTree.Node): readonly Known[] {
  const known: Known[] = [];
  const pending = [statement];
  for (const current of pending) {
    if (current.type === AST_NODE_TYPES.IfStatement) {
      const fact = knownAfter(current);
      appendAll(known, fact === undefined ? [] : [fact]);
      appendAll(
        pending,
        fact?.isTrue === false && current.alternate !== null ? [current.alternate] : [],
      );
    }
  }
  return known;
}

function statementsIn(parent: TSESTree.Node): readonly TSESTree.Node[] {
  return parent.type === AST_NODE_TYPES.BlockStatement || parent.type === AST_NODE_TYPES.Program
    ? parent.body
    : [];
}

function knownInside(parent: TSESTree.Node, child: TSESTree.Node): readonly Known[] {
  if (
    parent.type === AST_NODE_TYPES.IfStatement ||
    parent.type === AST_NODE_TYPES.ConditionalExpression
  ) {
    return parent.test === child
      ? []
      : [{ test: parent.test, isTrue: parent.consequent === child }];
  }
  if (parent.type === AST_NODE_TYPES.LogicalExpression) {
    return parent.right === child && parent.operator !== '??'
      ? [{ test: parent.left, isTrue: parent.operator === '&&' }]
      : [];
  }
  const statements = statementsIn(parent);
  return statements
    .slice(
      0,
      Math.max(
        0,
        statements.findIndex((statement) => statement === child),
      ),
    )
    .flatMap(afterStatement);
}

export function isWholeResult(context: Context, site: TSESTree.Node, subject: Subject): boolean {
  const known: Known[] = [];
  let child = site;
  for (const parent of ancestorsOf(site)) {
    appendAll(known, knownInside(parent, child));
    child = parent;
  }
  const seen = new Set<string>();
  for (const fact of known) {
    const plain = { ...fact, test: unwrapped(fact.test) };
    if (staysBelow(context, subject, plain)) {
      return true;
    }
    const key = `${plain.test.range.join('-')}:${String(plain.isTrue)}`;
    appendAll(known, seen.has(key) ? [] : partsOf(context, plain));
    seen.add(key);
  }
  return false;
}
