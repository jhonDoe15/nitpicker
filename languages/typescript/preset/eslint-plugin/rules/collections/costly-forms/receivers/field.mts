import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../typed/node-views.mts';
import { ancestorsOf, contains, variableNamed } from '../../../analysis/ancestry/ancestry.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import {
  allNodes,
  memberChain,
  memberName,
  outerOf,
  repeatsAround,
  someNode,
  unwrapped,
} from '../repeated-runs.mts';
import {
  fieldNameOf,
  isAssignmentTarget,
  isPrivateField,
  isReadOnlyUse,
} from './read-only-uses.mts';
import { isMutation, KEEPING_METHODS, MUTATORS } from './uses.mts';

const { DefinitionType } = TSESLint.Scope;

export function thisField(member: TSESTree.MemberExpression): string | undefined {
  const object = unwrapped(member.object);
  return object.type === AST_NODE_TYPES.ThisExpression ? fieldNameOf(member) : undefined;
}

function isConstructorCode(node: TSESTree.Node, classBody: TSESTree.ClassBody): boolean {
  const method = classBody.body.find((element) => contains(element, node));
  return method?.type === AST_NODE_TYPES.MethodDefinition && method.kind === 'constructor';
}

function isInMethod(node: TSESTree.Node, classBody: TSESTree.ClassBody): boolean {
  const member = classBody.body.find((element) => contains(element, node));
  return member?.type === AST_NODE_TYPES.MethodDefinition;
}

function touchesField(node: TSESTree.Node, field: string): node is TSESTree.MemberExpression {
  return node.type === AST_NODE_TYPES.MemberExpression && thisField(node) === field;
}

function isHandedIn(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const value = memberChain(node).at(-1);
  if (value?.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = variableNamed(sourceCode, value)?.defs[0];
  return (
    definition?.type === DefinitionType.Parameter &&
    definition.node.parent.type === AST_NODE_TYPES.MethodDefinition
  );
}

function callsHandedIn(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return isHandedIn(sourceCode, callee);
  }
  const name = memberName(callee) ?? '';
  return !KEEPING_METHODS.has(name) && !MUTATORS.has(name) && isHandedIn(sourceCode, callee.object);
}

function mayRefill(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  if (
    node.type === AST_NODE_TYPES.AwaitExpression ||
    node.type === AST_NODE_TYPES.YieldExpression
  ) {
    return true;
  }
  if (node.type !== AST_NODE_TYPES.CallExpression) {
    return false;
  }
  const callee = unwrapped(node.callee);
  const ownMethod =
    callee.type === AST_NODE_TYPES.MemberExpression &&
    unwrapped(callee.object).type === AST_NODE_TYPES.ThisExpression;
  return (
    ownMethod ||
    node.arguments.some((a) => a.type === AST_NODE_TYPES.ThisExpression) ||
    callsHandedIn(sourceCode, callee)
  );
}

function repeatedCode(search: TSESTree.Node): TSESTree.Node[] {
  const callbacks = ancestorsOf(search).filter((node) => isFunction(node));
  return [
    ...repeatsAround(search),
    ...callbacks.flatMap((node) => {
      const call = outerOf(node).parent;
      return call?.type === AST_NODE_TYPES.CallExpression ? [call] : [];
    }),
  ];
}

export function fieldSource(
  sourceCode: SourceCode,
  member: TSESTree.MemberExpression,
): { readonly boundary: TSESTree.Node; readonly plain: boolean } | undefined {
  const field = thisField(member);
  const classBody = ancestorsOf(member).find(
    (node): node is TSESTree.ClassBody => node.type === AST_NODE_TYPES.ClassBody,
  );
  if (field === undefined || classBody === undefined || !isPrivateField(classBody, field)) {
    return undefined;
  }
  const touches = allNodes(classBody).filter((node) => touchesField(node, field));
  const refills = touches.filter(
    (node) => isAssignmentTarget(node) && !isConstructorCode(node, classBody),
  );
  const changed =
    refills.some((node) => !isInMethod(node, classBody)) ||
    touches.some((node) => !isAssignmentTarget(node) && (isMutation(node) || !isReadOnlyUse(node)));
  const unsafe =
    refills.length > 0 &&
    repeatedCode(member).some((code) =>
      someNode(
        code,
        (node) =>
          mayRefill(sourceCode, node) || (touchesField(node, field) && isAssignmentTarget(node)),
      ),
    );
  return changed || unsafe ? undefined : { boundary: classBody, plain: refills.length === 0 };
}
