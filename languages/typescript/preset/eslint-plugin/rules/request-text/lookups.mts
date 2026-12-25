import type TypeScript from 'typescript';
import { ts } from '../typed/typescript-views.mts';
import { parentOf } from '../../../../adapters/typed/typescript-program.mts';
import { nameOf } from '../request-inputs/bindings/import-bindings.mts';
import { calleeName } from '../request-inputs/sources/request-calls.mts';

const IDENTIFIER_WORDS = ['Id', 'Ids', 'Uuid', 'Guid', 'Key', 'Token', 'Code', 'Slug', 'Hash'];
const IDENTIFIER_SUFFIX = [...IDENTIFIER_WORDS, 'Status', 'Type', 'Role', 'Kind'].join('|');
const IDENTIFIER_WHOLE = [
  ...IDENTIFIER_SUFFIX.split('|'),
  'Sort',
  'Order',
  'Page',
  'Limit',
  'Offset',
  'Cursor',
]
  .map((word) => word.toLowerCase())
  .join('|');
const IDENTIFIER_NAME = new RegExp(
  `(?:^|[a-z])(?:${IDENTIFIER_SUFFIX})$|^(?:${IDENTIFIER_WHOLE})$`,
  'u',
);
const LOOKUP_NAMES = [
  'Like|ILike|like|ilike|notLike|eq|ne|Equal|where|andWhere|orWhere',
  'whereLike|whereILike|having|search\\w*|find\\w*By\\w*',
].join('|');
const LOOKUP_CALL = new RegExp(`^(?:${LOOKUP_NAMES})$`, 'u');
const FILTER_CALL =
  /^(?:find|findOne|findAll|findBy|findOneBy|countBy|existsBy|exists|count|countDocuments)$/u;
const SQL_CALL = /^(?:query|execute|raw|queryRaw|\$queryRaw|\$queryRawUnsafe|all|get|run)$/u;
const SQL_TAG = /^(?:sql|query|\$queryRaw)$/u;
const SQL_TEXT = /\b(?:where|like|having)\b/iu;
const TEXT_KEYS = new Set<string | undefined>([
  'contains',
  'startsWith',
  'endsWith',
  'equals',
  'search',
]);
const FILTER_KEYS = new Set<string | undefined>(['where', 'filter']);
const PASS_THROUGH = new Set<string>(['toLowerCase', 'toUpperCase', 'toString', 'normalize']);

type FilterScope = {
  readonly keys: (string | undefined)[];
  readonly call: TypeScript.CallExpression | undefined;
};

export function isIdentifierName(name: string | undefined): boolean {
  return name !== undefined && IDENTIFIER_NAME.test(name);
}

export function ancestorsOf(node: TypeScript.Node): TypeScript.Node[] {
  const chain = [node];
  for (const current of chain) {
    const parent = parentOf(current);
    if (parent !== undefined) {
      chain.push(parent);
    }
  }
  return chain.slice(1);
}

function isPassThroughCall(parent: TypeScript.Node, current: TypeScript.Node): boolean {
  const callee = ts.isCallExpression(parent) ? parent.expression : undefined;
  return (
    callee === current &&
    ts.isPropertyAccessExpression(callee) &&
    PASS_THROUGH.has(callee.name.text)
  );
}

function isWrapper(parent: TypeScript.Node): boolean {
  return (
    ts.isParenthesizedExpression(parent) ||
    ts.isAsExpression(parent) ||
    ts.isNonNullExpression(parent) ||
    ts.isTemplateSpan(parent) ||
    ts.isTemplateExpression(parent)
  );
}

function isValueOperand(parent: TypeScript.Node, current: TypeScript.Node): boolean {
  return (
    (ts.isBinaryExpression(parent) && (parent.left === current || isConcatenation(parent))) ||
    (ts.isConditionalExpression(parent) && parent.condition !== current)
  );
}

function isNormalisingAccess(parent: TypeScript.Node, current: TypeScript.Node): boolean {
  return (
    ts.isPropertyAccessExpression(parent) &&
    parent.expression === current &&
    PASS_THROUGH.has(parent.name.text) &&
    ts.isCallExpression(parent.parent)
  );
}

function passesThrough(parent: TypeScript.Node, current: TypeScript.Node): boolean {
  return (
    isWrapper(parent) ||
    isValueOperand(parent, current) ||
    isNormalisingAccess(parent, current) ||
    isPassThroughCall(parent, current)
  );
}

function isConcatenation(binary: TypeScript.BinaryExpression): boolean {
  return binary.operatorToken.kind === ts.SyntaxKind.PlusToken;
}

function climbed(node: TypeScript.Node): TypeScript.Node {
  let current = node;
  for (const parent of ancestorsOf(node)) {
    if (!passesThrough(parent, current)) {
      return current;
    }
    current = parent;
  }
  return current;
}

function sqlText(call: TypeScript.CallExpression): boolean {
  const [first] = call.arguments;
  return first !== undefined && ts.isStringLiteralLike(first) && SQL_TEXT.test(first.text);
}

function inCallArgument(call: TypeScript.CallExpression, node: TypeScript.Node): boolean {
  const name = calleeName(call);
  if (name === undefined || !call.arguments.some((argument) => argument === node)) {
    return false;
  }
  return LOOKUP_CALL.test(name) && !isIdentifierName(name.replace(/^find\w*By/u, ''));
}

function filterKeys(node: TypeScript.Node): FilterScope {
  const keys: (string | undefined)[] = [];
  for (const current of ancestorsOf(node)) {
    if (ts.isPropertyAssignment(current)) {
      keys.push(nameOf(current.name));
    }
    if (ts.isCallExpression(current) || ts.isFunctionLike(current)) {
      return { keys, call: ts.isCallExpression(current) ? current : undefined };
    }
  }
  return { keys, call: undefined };
}

function inFilterObject(node: TypeScript.Node, key: string | undefined): boolean {
  if (isIdentifierName(key)) {
    return false;
  }
  if (TEXT_KEYS.has(key)) {
    return true;
  }
  const { keys, call } = filterKeys(node);
  const directArgument =
    keys.length === 0 && call !== undefined && FILTER_CALL.test(String(calleeName(call)));
  return directArgument || keys.some((outer) => FILTER_KEYS.has(outer));
}

function parameterCall(node: TypeScript.Node): TypeScript.CallExpression | undefined {
  const array = node.parent;
  const call = ts.isArrayLiteralExpression(array) ? array.parent : undefined;
  return call !== undefined &&
    ts.isCallExpression(call) &&
    call.arguments.some((argument) => argument === array)
    ? call
    : undefined;
}

function isTaggedSqlValue(node: TypeScript.Node): boolean {
  const span = node.parent;
  const template = ts.isTemplateSpan(span) ? span.parent.parent : undefined;
  return (
    template !== undefined &&
    ts.isTaggedTemplateExpression(template) &&
    SQL_TAG.test(template.tag.getText())
  );
}

function inSql(node: TypeScript.Node): boolean {
  const call = parameterCall(node);
  if (call !== undefined) {
    return SQL_CALL.test(String(calleeName(call))) && sqlText(call);
  }
  return isTaggedSqlValue(node);
}

export function reachesLookup(expression: TypeScript.Node): boolean {
  const node = climbed(expression);
  const { parent } = node;
  if (ts.isCallExpression(parent)) {
    return inCallArgument(parent, node);
  }
  if (ts.isPropertyAssignment(parent) && parent.initializer === node) {
    return inFilterObject(parent, nameOf(parent.name));
  }
  return ts.isShorthandPropertyAssignment(parent)
    ? inFilterObject(parent, parent.name.text)
    : inSql(node);
}
