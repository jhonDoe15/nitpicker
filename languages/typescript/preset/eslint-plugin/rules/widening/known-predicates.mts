import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { findVariable } from '../analysis/constant-resolution.mts';
import { typeServices, type Context } from '../security/security-values.mts';
import { ts } from '../typed/typescript-views.mts';

type FunctionNode =
  TSESTree.ArrowFunctionExpression | TSESTree.FunctionDeclaration | TSESTree.FunctionExpression;

export type KnownPredicateCall = {
  readonly predicate: string;
  readonly argument: string;
  readonly type: string;
};

function isFunction(node: TSESTree.Node | undefined): node is FunctionNode {
  return (
    node?.type === AST_NODE_TYPES.FunctionDeclaration ||
    node?.type === AST_NODE_TYPES.FunctionExpression ||
    node?.type === AST_NODE_TYPES.ArrowFunctionExpression
  );
}

function functionOf(definition: TSESTree.Node): FunctionNode | undefined {
  if (isFunction(definition)) {
    return definition;
  }
  const init =
    definition.type === AST_NODE_TYPES.VariableDeclarator && definition.parent.kind === 'const'
      ? (definition.init ?? undefined)
      : undefined;
  return isFunction(init) ? init : undefined;
}

function isUnknownParameter(
  parameter: TSESTree.Parameter | undefined,
): parameter is TSESTree.Identifier {
  return (
    parameter?.type === AST_NODE_TYPES.Identifier &&
    parameter.typeAnnotation?.typeAnnotation.type === AST_NODE_TYPES.TSUnknownKeyword
  );
}

function guardsParameter(
  predicate: TSESTree.TypeNode | undefined,
  parameter: TSESTree.Identifier,
): boolean {
  return (
    predicate?.type === AST_NODE_TYPES.TSTypePredicate &&
    !predicate.asserts &&
    predicate.parameterName.type === AST_NODE_TYPES.Identifier &&
    predicate.parameterName.name === parameter.name
  );
}

function isUnknownPredicate(fn: FunctionNode): boolean {
  const [parameter] = fn.params;
  return (
    fn.params.length === 1 &&
    isUnknownParameter(parameter) &&
    guardsParameter(fn.returnType?.typeAnnotation, parameter)
  );
}

function localPredicate(context: Context, call: TSESTree.CallExpression): FunctionNode | undefined {
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.Identifier) {
    return undefined;
  }
  const definition = findVariable(context, callee, callee.name)?.defs[0]?.node;
  const fn = definition === undefined ? undefined : functionOf(definition);
  return fn !== undefined && isUnknownPredicate(fn) ? fn : undefined;
}

function isOpen(type: TypeScript.Type): boolean {
  return (type.flags & (ts.TypeFlags.Any | ts.TypeFlags.Unknown | ts.TypeFlags.Never)) !== 0;
}

function assertedPredicate(
  context: Context,
  call: TSESTree.CallExpression,
): TSESTree.TSTypePredicate | undefined {
  const fn = call.arguments.length === 1 ? localPredicate(context, call) : undefined;
  const asserted = fn?.returnType?.typeAnnotation;
  return asserted?.type === AST_NODE_TYPES.TSTypePredicate ? asserted : undefined;
}

function isKnown(
  checker: TypeScript.TypeChecker,
  given: TypeScript.Type,
  target: TypeScript.Type | undefined,
): target is TypeScript.Type {
  return (
    target !== undefined &&
    !isOpen(given) &&
    !isOpen(target) &&
    checker.isTypeAssignableTo(given, target)
  );
}

export function knownPredicateCall(
  context: Context,
  call: TSESTree.CallExpression,
): KnownPredicateCall | undefined {
  const services = typeServices(context);
  const [argument] = call.arguments;
  const asserted = assertedPredicate(context, call);
  if (services === undefined || argument === undefined || asserted === undefined) {
    return undefined;
  }
  const checker = services.program.getTypeChecker();
  const given = services.getTypeAtLocation(argument);
  const written = asserted.typeAnnotation?.typeAnnotation;
  const target = written && services.getTypeAtLocation(written);
  return isKnown(checker, given, target)
    ? {
        predicate: context.sourceCode.getText(call.callee),
        argument: context.sourceCode.getText(argument),
        type: checker.typeToString(target),
      }
    : undefined;
}
