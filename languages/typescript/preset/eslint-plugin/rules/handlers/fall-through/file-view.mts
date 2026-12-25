import { AST_NODE_TYPES, ASTUtils, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { chainEnd, depthFirst } from '../../../../../../../shared/traversal.mts';
import type { Definition } from '../../../../libraries/typed/library-types.mts';
import { syntaxChildren } from '../../decided/syntax.mts';
import { nameOf, type SourceCode } from '../../typed/node-views.mts';
import { ancestorsOf } from '../../analysis/ancestry/ancestry.mts';
import { enclosingFunction, isFunction, type FunctionNode } from '../../typed/syntax-views.mts';

const { DefinitionType } = TSESLint.Scope;
export const RESPONSES: ReadonlySet<string> = new Set(['res', 'response', 'reply']);
const WRAPPERS = new Set<string>([
  AST_NODE_TYPES.TSAsExpression,
  AST_NODE_TYPES.TSSatisfiesExpression,
  AST_NODE_TYPES.TSNonNullExpression,
  AST_NODE_TYPES.TSTypeAssertion,
  AST_NODE_TYPES.ChainExpression,
]);

export type Stage = 'open' | 'handed' | 'answered';
export type File = {
  readonly code: SourceCode;
  readonly verdicts: Map<string, 'holds' | 'fails' | 'unknown'>;
  readonly written: Map<TSESTree.Node, ReadonlySet<string>>;
  readonly stages: Map<TSESTree.Node, Map<Stage, readonly Stage[]>>;
  readonly flags: Map<Definition['node'], ReadonlySet<string>>;
  readonly steps: Map<TSESTree.Node, number>;
};

export function fileOf(code: SourceCode): File {
  return {
    code,
    verdicts: new Map(),
    written: new Map(),
    stages: new Map(),
    flags: new Map(),
    steps: new Map(),
  };
}

export function subtree(node: TSESTree.Node): TSESTree.Node[] {
  return [...depthFirst(node, syntaxChildren)];
}

export function shownText(file: File, node: TSESTree.Node): string {
  return file.code
    .getText(node)
    .replaceAll(/\s+/gu, '')
    .replaceAll('?.[', '[')
    .replaceAll('?.(', '(')
    .replaceAll('?.', '.')
    .replaceAll('!.', '.');
}

export function bare(node: TSESTree.Node): TSESTree.Node {
  return chainEnd<TSESTree.Node>(node, (link) => {
    if (link.type === AST_NODE_TYPES.AwaitExpression) {
      return link.argument;
    }
    return WRAPPERS.has(link.type) && 'expression' in link && typeof link.expression === 'object'
      ? link.expression
      : undefined;
  });
}

export function namedMember(node: TSESTree.Node | undefined): string | undefined {
  return node?.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier
    ? node.property.name
    : undefined;
}

export function objectOf(node: TSESTree.Node): TSESTree.Node | undefined {
  return node.type === AST_NODE_TYPES.MemberExpression ? node.object : undefined;
}

export function rootOf(node: TSESTree.Node): TSESTree.Node {
  return chainEnd<TSESTree.Node>(bare(node), (link) => {
    const object = objectOf(link);
    return object === undefined ? undefined : bare(object);
  });
}

export function isNullish(node: TSESTree.Node): boolean {
  return (
    (node.type === AST_NODE_TYPES.Literal && node.raw === 'null') ||
    (node.type === AST_NODE_TYPES.Identifier && node.name === 'undefined')
  );
}

export function definitionOf(file: File, node: TSESTree.Node): Definition | undefined {
  return node.type === AST_NODE_TYPES.Identifier
    ? ASTUtils.findVariable(file.code.getScope(node), node)?.defs[0]
    : undefined;
}

export function parameterOf(file: File, node: TSESTree.Node): FunctionNode | undefined {
  const definition = definitionOf(file, node);
  return definition?.type === DefinitionType.Parameter && isFunction(definition.node)
    ? definition.node
    : undefined;
}

export function calledBy(fn: TSESTree.Node): TSESTree.Expression | undefined {
  return fn.parent?.type === AST_NODE_TYPES.CallExpression ? fn.parent.callee : undefined;
}

export function isCaught(file: File, node: TSESTree.Node): boolean {
  const fn = parameterOf(file, node);
  return fn === undefined
    ? definitionOf(file, node)?.type === DefinitionType.CatchClause
    : namedMember(calledBy(fn)) === 'catch';
}

export function isResponse(file: File, node: TSESTree.Node): boolean {
  if (!RESPONSES.has(nameOf(node) ?? '')) {
    return false;
  }
  const fn = parameterOf(file, node);
  return fn !== undefined && namedMember(calledBy(fn)) !== 'then';
}

export function enclosingStatement(node: TSESTree.Node): TSESTree.Node | undefined {
  const around = [node, ...ancestorsOf(node)];
  const end = around.findIndex((link) => link !== node && isFunction(link));
  return around
    .slice(0, end === -1 ? undefined : end)
    .find(({ type }) => type.endsWith('Statement') || type === AST_NODE_TYPES.VariableDeclaration);
}

function writtenBy(node: TSESTree.Node): TSESTree.Node | undefined {
  if (
    node.type === AST_NODE_TYPES.AssignmentExpression ||
    node.type === AST_NODE_TYPES.ForOfStatement ||
    node.type === AST_NODE_TYPES.ForInStatement
  ) {
    return node.left.type === AST_NODE_TYPES.VariableDeclaration ? undefined : node.left;
  }
  if (node.type === AST_NODE_TYPES.UpdateExpression || isDelete(node)) {
    return node.argument;
  }
  return node.type === AST_NODE_TYPES.VariableDeclarator ? node.id : undefined;
}

export function isDelete(node: TSESTree.Node): node is TSESTree.UnaryExpression {
  return node.type === AST_NODE_TYPES.UnaryExpression && node.operator === 'delete';
}

function namesWritten(file: File, target: TSESTree.Node): string[] {
  const inner = bare(target);
  if (inner.type === AST_NODE_TYPES.MemberExpression) {
    return [shownText(file, inner)];
  }
  return subtree(inner).flatMap((node) =>
    node.type === AST_NODE_TYPES.Identifier ? [node.name] : [],
  );
}

export function writtenIn(file: File, node: TSESTree.Node): ReadonlySet<string> {
  const known = file.written.get(node);
  if (known !== undefined) {
    return known;
  }
  const targets = subtree(node).flatMap((inner) => writtenBy(inner) ?? []);
  const found = new Set(targets.flatMap((target) => namesWritten(file, target)));
  file.written.set(node, found);
  return found;
}

const UNSET = new Set(['null', 'undefined', 'false']);

function isUnset(file: File, target: TSESTree.Node): boolean {
  const definition = definitionOf(file, target);
  if (definition?.type !== DefinitionType.Variable) {
    return false;
  }
  const { init } = definition.node;
  return init === null || UNSET.has(shownText(file, init));
}

export function setBy(file: File, block: TSESTree.Node): string[] {
  const fn = enclosingFunction(block);
  return subtree(block).flatMap((node) => {
    if (node.type !== AST_NODE_TYPES.AssignmentExpression || enclosingFunction(node) !== fn) {
      return [];
    }
    const target = bare(node.left);
    const isSet = target.type === AST_NODE_TYPES.MemberExpression || isUnset(file, target);
    return isSet ? [shownText(file, target)] : [];
  });
}
