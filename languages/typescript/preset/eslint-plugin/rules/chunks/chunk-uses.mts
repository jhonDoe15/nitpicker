import { AST_NODE_TYPES, ASTUtils, type TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { isFirstArgumentOfMethod } from '../typed/node-views.mts';
import { contains, scopeChain } from '../analysis/ancestry/ancestry.mts';
import { ASSERTION_WRAPPERS, unwrapOf } from '../typed/syntax-views.mts';
import type { Chunk } from './chunk-sources.mts';

export type Use =
  | { readonly kind: 'collected'; readonly node: TSESTree.Node; readonly target: string }
  | { readonly kind: 'decoded'; readonly node: TSESTree.Node }
  | { readonly kind: 'matched'; readonly node: TSESTree.Node; readonly method: string };

const MATCHERS = new Set(['includes', 'indexOf', 'startsWith', 'endsWith', 'match', 'search']);
const TEXT_ENCODINGS = new Set(['utf8', 'utf-8']);
const PLAIN_SEARCHES = new Set(['includes', 'indexOf', 'startsWith', 'endsWith']);
const ASCII_SAFE_ENCODINGS = new Set([...TEXT_ENCODINGS, 'ascii', 'latin1', 'binary']);
const LARGEST_BYTE = 0xff;

function isTextEncoding(encoding: TSESTree.Node | undefined): boolean {
  return (
    encoding === undefined ||
    (encoding.type === AST_NODE_TYPES.Literal && TEXT_ENCODINGS.has(String(encoding.value)))
  );
}

function isTextCall(call: TSESTree.CallExpression, chunk: TSESTree.Node): boolean {
  const { callee } = call;
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name === 'String' && call.arguments[0] === chunk;
  }
  const decodes =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    callee.object === chunk &&
    callee.property.type === AST_NODE_TYPES.Identifier &&
    callee.property.name === 'toString';
  return decodes && isTextEncoding(call.arguments[0]);
}

function asText(identifier: TSESTree.Identifier): TSESTree.Node {
  const parent = identifier.parent;
  const call = parent.type === AST_NODE_TYPES.MemberExpression ? parent.parent : parent;
  const wrapped = call.type === AST_NODE_TYPES.CallExpression && isTextCall(call, identifier);
  return wrapped ? call : identifier;
}

function textNodes(
  sourceCode: Readonly<TSESLint.SourceCode>,
  identifier: TSESTree.Identifier,
): TSESTree.Node[] {
  const text = asText(identifier);
  const declarator = text.parent;
  const alias =
    text !== identifier &&
    declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.init === text &&
    declarator.id.type === AST_NODE_TYPES.Identifier
      ? sourceCode.getDeclaredVariables(declarator)[0]
      : undefined;
  const aliased = (alias?.references ?? [])
    .filter((reference) => reference.init !== true)
    .map((reference) => reference.identifier);
  return [text, ...aliased];
}

function targetName(
  sourceCode: Readonly<TSESLint.SourceCode>,
  target: TSESTree.Node,
  inside: TSESTree.Node,
): string | undefined {
  if (target.type === AST_NODE_TYPES.MemberExpression) {
    return sourceCode.getText(target);
  }
  if (target.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const variable = scopeChain(sourceCode.getScope(inside))
    .map((scope) => scope.set.get(target.name))
    .find((found) => found !== undefined);
  if (variable === undefined) {
    return undefined;
  }
  const declaredInside = variable.identifiers.some(
    (id) => id.range[0] >= inside.range[0] && id.range[1] <= inside.range[1],
  );
  return declaredInside ? undefined : target.name;
}

function longAppend(
  sourceCode: Readonly<TSESLint.SourceCode>,
  { left, operator, parent }: TSESTree.BinaryExpression,
): TSESTree.AssignmentExpression | undefined {
  if (
    operator !== '+' ||
    parent.type !== AST_NODE_TYPES.AssignmentExpression ||
    parent.operator !== '='
  ) {
    return undefined;
  }
  const [before, target] = [left, parent.left].map((side) =>
    sourceCode.getText(unwrapOf(side, ASSERTION_WRAPPERS)),
  );
  return before === target ? parent : undefined;
}

function appendOf(
  sourceCode: Readonly<TSESLint.SourceCode>,
  text: TSESTree.Node,
): TSESTree.AssignmentExpression | undefined {
  const sum = text.parent;
  if (sum?.type === AST_NODE_TYPES.AssignmentExpression) {
    return sum.operator === '+=' && sum.right === text ? sum : undefined;
  }
  return sum?.type === AST_NODE_TYPES.BinaryExpression && sum.right === text
    ? longAppend(sourceCode, sum)
    : undefined;
}

function collectedUse(
  sourceCode: Readonly<TSESLint.SourceCode>,
  text: TSESTree.Node,
  inside: TSESTree.Node,
): Use | undefined {
  const node = appendOf(sourceCode, text);
  const target =
    node === undefined
      ? undefined
      : targetName(sourceCode, unwrapOf(node.left, ASSERTION_WRAPPERS), inside);
  return node === undefined || target === undefined
    ? undefined
    : { kind: 'collected', node, target };
}

function hasStreamOption(argument: TSESTree.CallExpressionArgument | undefined): boolean {
  if (argument === undefined) {
    return false;
  }
  return (
    argument.type !== AST_NODE_TYPES.ObjectExpression ||
    argument.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.SpreadElement ||
        (property.key.type === AST_NODE_TYPES.Identifier && property.key.name === 'stream'),
    )
  );
}

function matcherName(text: TSESTree.Node): string | undefined {
  const parent = text.parent;
  if (
    parent?.type === AST_NODE_TYPES.MemberExpression &&
    parent.object === text &&
    parent.property.type === AST_NODE_TYPES.Identifier &&
    MATCHERS.has(parent.property.name) &&
    parent.parent.type === AST_NODE_TYPES.CallExpression &&
    parent.parent.callee === parent
  ) {
    return parent.property.name;
  }
  return undefined;
}

function searchesOneByte(
  sourceCode: Readonly<TSESLint.SourceCode>,
  call: TSESTree.CallExpression,
  rawChunk: boolean,
): boolean {
  const [separator, ...rest] = call.arguments.map(
    (argument) => ASTUtils.getStaticValue(argument, sourceCode.getScope(argument))?.value,
  );
  if (rest.some((value) => typeof value === 'string' && !ASCII_SAFE_ENCODINGS.has(value))) {
    return false;
  }
  if (typeof separator === 'number') {
    return rawChunk && Number.isInteger(separator) && separator >= 0 && separator <= LARGEST_BYTE;
  }
  return typeof separator === 'string' && separator.length === 1 && separator <= '\x7f';
}

function isOneByteSearch(
  sourceCode: Readonly<TSESLint.SourceCode>,
  call: TSESTree.Node | undefined,
  rawChunk: boolean,
): boolean {
  return (
    call?.type === AST_NODE_TYPES.CallExpression && searchesOneByte(sourceCode, call, rawChunk)
  );
}

function matchedUse(
  sourceCode: Readonly<TSESLint.SourceCode>,
  text: TSESTree.Node,
  rawChunk: boolean,
): Use | undefined {
  const method = matcherName(text) ?? (isFirstArgumentOfMethod(text, 'test') ? 'test' : undefined);
  const node = text.parent;
  if (node === undefined || method === undefined) {
    return undefined;
  }
  return PLAIN_SEARCHES.has(method) && isOneByteSearch(sourceCode, node.parent, rawChunk)
    ? undefined
    : { kind: 'matched', node, method };
}

function decodeCall(
  identifier: TSESTree.Identifier,
  isDecoder: (receiver: TSESTree.Node) => boolean,
): TSESTree.CallExpression | undefined {
  const parent = identifier.parent;
  const decode =
    parent.type === AST_NODE_TYPES.CallExpression &&
    parent.arguments[0] === identifier &&
    parent.callee.type === AST_NODE_TYPES.MemberExpression &&
    parent.callee.property.type === AST_NODE_TYPES.Identifier &&
    parent.callee.property.name === 'decode' &&
    isDecoder(parent.callee.object);
  return decode && !hasStreamOption(parent.arguments[1]) ? parent : undefined;
}

function textUses(
  sourceCode: Readonly<TSESLint.SourceCode>,
  identifier: TSESTree.Identifier,
  scopeNode: TSESTree.Node,
): Use[] {
  return textNodes(sourceCode, identifier).flatMap(
    (text): Use | readonly Use[] =>
      collectedUse(sourceCode, text, scopeNode) ??
      matchedUse(sourceCode, text, text === identifier) ??
      [],
  );
}

export function usesOf(
  sourceCode: Readonly<TSESLint.SourceCode>,
  chunk: Chunk,
  isDecoder: (receiver: TSESTree.Node) => boolean,
): Use[] {
  return chunk.variable.references.flatMap((reference): Use[] => {
    const identifier = reference.identifier;
    if (
      identifier.type !== AST_NODE_TYPES.Identifier ||
      reference.init === true ||
      !contains(chunk.scopeNode, identifier)
    ) {
      return [];
    }
    const decoded = decodeCall(identifier, isDecoder);
    return decoded === undefined
      ? textUses(sourceCode, identifier, chunk.scopeNode)
      : [{ kind: 'decoded', node: decoded }];
  });
}
