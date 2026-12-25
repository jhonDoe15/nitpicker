import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { findVariable, isFunctionNode } from '../../constant-resolution.mts';
import { buildsArray } from '../../static-shapes.mts';
import type { FileContext } from '../../../typed/node-views.mts';
import type { FunctionNode } from '../../../typed/syntax-views.mts';
import { nameRoute, patternRoute, type Route } from '../declared-types.mts';
import { isConstAssertion, memberStep, propertyValue } from '../member-steps.mts';
import { functionAt } from '../source-modules.mts';
import {
  isEveryWayArray,
  listShape,
  OTHER,
  shapeOf,
  shapeOfAll,
  type Candidate,
  type Shape,
} from './candidates.mts';
import { makesLines, returnedValues } from './function-lists.mts';
import { typeShape } from './type-shapes.mts';

const UNTYPED_FILE = /\.(?:[cm]?js|jsx)$/u;

function routeShape(candidate: Candidate, route: Route | undefined): Shape {
  return route === undefined ? OTHER : { all: [{ ...candidate, ...route }] };
}

function returnedShape(candidate: Candidate, called: FunctionNode): Shape {
  if (called.generator || makesLines(called.body, candidate.steps[0])) {
    return OTHER;
  }
  if (called.returnType !== undefined) {
    return shapeOf(candidate, called.returnType.typeAnnotation);
  }
  return called.async && !candidate.awaited ? OTHER : shapeOfAll(candidate, returnedValues(called));
}

function callShape(candidate: Candidate, call: TSESTree.CallExpression): Shape {
  if (candidate.steps.length === 0 && buildsArray(candidate.module, call)) {
    return 'array';
  }
  const called = functionAt(candidate.module, call.callee);
  return called !== undefined && isFunctionNode(called.node)
    ? returnedShape({ ...candidate, module: called.module }, called.node)
    : OTHER;
}

function memberShape(candidate: Candidate, member: TSESTree.MemberExpression): Shape {
  const route = nameRoute(candidate, member);
  if (route !== undefined) {
    return routeShape(candidate, route);
  }
  const step = memberStep(member);
  return step === undefined ? OTHER : shapeOf(candidate, member.object, [step, ...candidate.steps]);
}

function assertedShape(
  candidate: Candidate,
  asserted: TSESTree.TSAsExpression | TSESTree.TSTypeAssertion,
): Shape {
  const { expression, typeAnnotation } = asserted;
  return isConstAssertion(asserted)
    ? shapeOf(candidate, expression)
    : { first: [typeAnnotation, expression].map((node) => ({ ...candidate, node })) };
}

function wrappedShape(candidate: Candidate): Shape {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.TSAsExpression || node.type === AST_NODE_TYPES.TSTypeAssertion) {
    return assertedShape(candidate, node);
  }
  if (node.type === AST_NODE_TYPES.AwaitExpression) {
    return shapeOf({ ...candidate, awaited: true }, node.argument);
  }
  return node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? shapeOf(candidate, node.expression)
    : OTHER;
}

function choiceShape(candidate: Candidate): Shape {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return shapeOfAll(candidate, [node.consequent, node.alternate]);
  }
  return node.type === AST_NODE_TYPES.LogicalExpression && node.operator !== '&&'
    ? shapeOfAll(candidate, [node.left, node.right])
    : wrappedShape(candidate);
}

function isSetAnewUntyped(module: FileContext, name: TSESTree.Identifier): boolean {
  const references = findVariable(module, name, name.name)?.references ?? [];
  return (
    UNTYPED_FILE.test(module.filename) &&
    references.some((reference) => reference.isWrite() && reference.init !== true)
  );
}

function namedShape(candidate: Candidate): Shape {
  const { module, node } = candidate;
  if (node.type === AST_NODE_TYPES.Identifier) {
    return isSetAnewUntyped(module, node)
      ? OTHER
      : routeShape(candidate, nameRoute(candidate, node));
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return memberShape(candidate, node);
  }
  return node.type === AST_NODE_TYPES.ArrayPattern ||
    node.type === AST_NODE_TYPES.AssignmentPattern ||
    node.type === AST_NODE_TYPES.ObjectPattern
    ? routeShape(candidate, patternRoute(candidate))
    : choiceShape(candidate);
}

function valueShape(candidate: Candidate): Shape {
  const { node, steps } = candidate;
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return listShape(
      candidate,
      node.elements.filter((element) => element !== null),
    );
  }
  if (node.type === AST_NODE_TYPES.ObjectExpression) {
    return shapeOf(candidate, propertyValue(node, steps[0]), steps.slice(1));
  }
  return node.type === AST_NODE_TYPES.CallExpression
    ? callShape(candidate, node)
    : namedShape(candidate);
}

export function isDeclaredArray(module: FileContext, node: TSESTree.Node | undefined): boolean {
  return (
    node !== undefined &&
    isEveryWayArray(
      { module, node, awaited: false, steps: [] },
      (candidate) => typeShape(candidate) ?? valueShape(candidate),
    )
  );
}
