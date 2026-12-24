import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import {
  ancestorsOf,
  contains,
  variableNamed,
  type SourceCode,
} from '../../../typed/node-views.mts';
import { isFunction } from '../../../typed/syntax-views.mts';
import { memberName, outerOf, someNode, unwrapped } from '../repeated-runs.mts';
import { repeatsAround } from '../scans/repetition.mts';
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
  const value = unwrapped(node);
  if (value.type === AST_NODE_TYPES.MemberExpression) {
    return isHandedIn(sourceCode, value.object);
  }
  if (value.type !== AST_NODE_TYPES.Identifier) {
    return false;
  }
  const definition = variableNamed(sourceCode, value)?.defs[0];
  return (
    definition?.type === DefinitionType.Parameter &&
    definition.node.parent?.type === AST_NODE_TYPES.MethodDefinition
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
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return true;
  }
  if (node.type === AST_NODE_TYPES.YieldExpression) {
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
  let refilled = false;
  const changed = someNode(classBody, (node) => {
    if (!touchesField(node, field)) {
      return false;
    }
    if (isAssignmentTarget(node)) {
      if (isConstructorCode(node, classBody)) {
        return false;
      }
      refilled = true;
      return !isInMethod(node, classBody);
    }
    return isMutation(node) || !isReadOnlyUse(node);
  });
  const unsafe =
    refilled &&
    repeatedCode(member).some((code) =>
      someNode(
        code,
        (node) =>
          mayRefill(sourceCode, node) || (touchesField(node, field) && isAssignmentTarget(node)),
      ),
    );
  return changed || unsafe ? undefined : { boundary: classBody, plain: !refilled };
}
