import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { globalName } from '../../reuse/kinds/construction-kinds.mts';
import { memberName, outerOf } from '../../collections/costly-forms/repeated-runs.mts';
import { isAssignmentTarget } from '../../collections/costly-forms/receivers/read-only-uses.mts';
import type { SourceCode } from '../../typed/node-views.mts';

const URL_PARTS = new Set([
  'hash',
  'host',
  'hostname',
  'href',
  'origin',
  'password',
  'pathname',
  'port',
  'protocol',
  'search',
  'username',
]);
const URL_TEXTS = new Set(['toJSON', 'toString']);

function callOf(member: TSESTree.Node): TSESTree.CallExpression | undefined {
  const callee = outerOf(member);
  const call = callee.parent;
  return call?.type === AST_NODE_TYPES.CallExpression && call.callee === callee ? call : undefined;
}

function isPartRead(node: TSESTree.Node): boolean {
  const outer = outerOf(node);
  const member = outer.parent;
  if (member?.type !== AST_NODE_TYPES.MemberExpression || member.object !== outer) {
    return false;
  }
  const name = String(memberName(member));
  const call = callOf(member);
  if (call !== undefined) {
    return URL_TEXTS.has(name) && call.arguments.length === 0;
  }
  return URL_PARTS.has(name) && !isAssignmentTarget(member);
}

function constDeclarator(node: TSESTree.Node): TSESTree.VariableDeclarator | undefined {
  const declarator = outerOf(node).parent;
  return declarator?.type === AST_NODE_TYPES.VariableDeclarator &&
    declarator.id.type === AST_NODE_TYPES.Identifier &&
    declarator.parent.kind === 'const'
    ? declarator
    : undefined;
}

function onlyPartsRead(sourceCode: SourceCode, node: TSESTree.NewExpression): boolean {
  if (isPartRead(node)) {
    return true;
  }
  const declarator = constDeclarator(node);
  if (declarator === undefined) {
    return false;
  }
  const references = sourceCode
    .getDeclaredVariables(declarator)
    .flatMap((variable) => variable.references)
    .filter((reference) => !reference.init);
  return references.length > 0 && references.every(({ identifier }) => isPartRead(identifier));
}

export function isConstantUrlRead(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.NewExpression &&
    globalName({ sourceCode }, node.callee, 'URL') &&
    onlyPartsRead(sourceCode, node)
  );
}
