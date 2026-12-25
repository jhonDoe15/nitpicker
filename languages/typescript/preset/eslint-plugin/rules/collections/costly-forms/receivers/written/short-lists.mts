import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import type { SourceCode } from '../../../../typed/node-views.mts';
import { ancestorsOf, variableNamed } from '../../../../analysis/ancestry/ancestry.mts';
import {
  allNodes,
  calledMember,
  constDeclarator,
  memberName,
  methodCallOn,
  numberValue,
  returnedExpression,
  unwrapped,
} from '../../repeated-runs.mts';
import { fieldNameOf, isAssignmentTarget } from '../read-only-uses.mts';

const { DefinitionType } = TSESLint.Scope;

const GROWING = new Set(['push', 'splice', 'unshift']);
const FEW_ITEMS = 100;
const KEEPING_LENGTH = new Set(['entries', 'filter', 'map', 'reverse', 'toReversed', 'toSorted']);
const OBJECT_LISTS = new Set(['entries', 'keys', 'values']);

type Parts = readonly TSESTree.Node[] | undefined;

function grows(node: TSESTree.Node): boolean {
  const method = methodCallOn(node);
  if (method?.call !== undefined) {
    return method.name !== undefined && GROWING.has(method.name);
  }
  return method !== undefined && isAssignmentTarget(method.member);
}

function isGrown(sourceCode: SourceCode, identifier: TSESTree.Identifier): boolean {
  const references = variableNamed(sourceCode, identifier)?.references ?? [];
  return references.some(({ identifier: use }) => {
    const { parent } = use;
    const held = parent.type === AST_NODE_TYPES.MemberExpression && parent.object === use;
    return grows(use) || (held && grows(parent));
  });
}

function isLiteralList(value: TSESTree.ArrayExpression): boolean {
  return (
    value.elements.length > 0 &&
    value.elements.every(
      (element) => element !== null && element.type !== AST_NODE_TYPES.SpreadElement,
    )
  );
}

function heldValue(sourceCode: SourceCode, node: TSESTree.Node): TSESTree.Expression | undefined {
  const value = unwrapped(node);
  if (value.type !== AST_NODE_TYPES.Identifier || isGrown(sourceCode, value)) {
    return undefined;
  }
  const held = constDeclarator(sourceCode, value);
  return held?.id.type === AST_NODE_TYPES.Identifier ? (held.init ?? undefined) : undefined;
}

function isProperty(entry: TSESTree.ObjectLiteralElement): entry is TSESTree.Property {
  return entry.type === AST_NODE_TYPES.Property;
}

function writtenObject(sourceCode: SourceCode, node: TSESTree.Node) {
  const held = heldValue(sourceCode, node);
  const value = held && unwrapped(held);
  if (value?.type !== AST_NODE_TYPES.ObjectExpression || value.properties.length === 0) {
    return undefined;
  }
  const { properties } = value;
  return properties.every(isProperty) ? properties : undefined;
}

function isEnum(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  return (
    node.type === AST_NODE_TYPES.Identifier &&
    variableNamed(sourceCode, node)?.defs[0]?.type === DefinitionType.TSEnumName
  );
}

function fieldValue(member: TSESTree.MemberExpression): Parts {
  const field = fieldNameOf(member);
  const body = ancestorsOf(member).find(
    (node): node is TSESTree.ClassBody => node.type === AST_NODE_TYPES.ClassBody,
  );
  const declared = body?.body.find(
    (element): element is TSESTree.PropertyDefinition =>
      element.type === AST_NODE_TYPES.PropertyDefinition &&
      (element.key.type === AST_NODE_TYPES.PrivateIdentifier
        ? `#${element.key.name}` === field
        : element.key.type === AST_NODE_TYPES.Identifier && element.key.name === field) &&
      (element.readonly ||
        element.accessibility === 'private' ||
        element.key.type === AST_NODE_TYPES.PrivateIdentifier),
  );
  if (body === undefined || declared?.value === null || declared?.value === undefined) {
    return undefined;
  }
  const changed = allNodes(body).some(
    (node) =>
      node.type === AST_NODE_TYPES.MemberExpression &&
      unwrapped(node.object).type === AST_NODE_TYPES.ThisExpression &&
      fieldNameOf(node) === field &&
      (isAssignmentTarget(node) || grows(node)),
  );
  return changed ? undefined : [declared.value];
}

function memberParts(sourceCode: SourceCode, member: TSESTree.MemberExpression): Parts {
  if (unwrapped(member.object).type === AST_NODE_TYPES.ThisExpression) {
    return fieldValue(member);
  }
  const name = memberName(member);
  const property = writtenObject(sourceCode, member.object)?.find(
    ({ key }) => key.type === AST_NODE_TYPES.Identifier && key.name === name,
  );
  return property && [property.value];
}

function hasLiteralBounds(call: TSESTree.CallExpression): boolean {
  const bounds = call.arguments.map((argument) => numberValue(argument));
  const [first, second] = bounds;
  if (first === undefined) {
    return false;
  }
  return bounds.length === 1 ? first < 0 : second !== undefined;
}

function hasLiteralLength(node: TSESTree.Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.ObjectExpression &&
    node.properties.some(
      (property) =>
        property.type === AST_NODE_TYPES.Property &&
        property.key.type === AST_NODE_TYPES.Identifier &&
        property.key.name === 'length' &&
        (numberValue(property.value) ?? Infinity) <= FEW_ITEMS,
    )
  );
}

function isListedObject(sourceCode: SourceCode, method: string, argument: TSESTree.Node): boolean {
  return (
    OBJECT_LISTS.has(method) &&
    (isEnum(sourceCode, argument) || writtenObject(sourceCode, argument) !== undefined)
  );
}

function staticParts(
  sourceCode: SourceCode,
  { object, method }: { object: string; method: string },
  [argument, mapper]: readonly TSESTree.Node[],
): Parts {
  if (object === 'Array') {
    return method === 'from' && mapper === undefined && hasLiteralLength(argument) ? [] : undefined;
  }
  return argument && isListedObject(sourceCode, method, argument) ? [] : undefined;
}

function calledName(callee: TSESTree.Node): string | undefined {
  if (callee.type === AST_NODE_TYPES.Identifier) {
    return callee.name;
  }
  return callee.type === AST_NODE_TYPES.MemberExpression ? memberName(callee) : undefined;
}

function memoParts(call: TSESTree.CallExpression): Parts {
  const name = calledName(unwrapped(call.callee));
  const made = name === 'useMemo' ? returnedExpression(call.arguments[0]) : undefined;
  return made && [made];
}

function methodParts(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  { method, object }: { method: string; object: TSESTree.Node },
): Parts {
  if (object.type === AST_NODE_TYPES.Identifier && ['Array', 'Object'].includes(object.name)) {
    return staticParts(sourceCode, { object: object.name, method }, call.arguments);
  }
  return KEEPING_LENGTH.has(method) ? [object] : memoParts(call);
}

function callParts(sourceCode: SourceCode, call: TSESTree.CallExpression): Parts {
  const callee = calledMember(call);
  const method = callee && memberName(callee);
  if (callee === undefined || method === undefined) {
    return memoParts(call);
  }
  if (method === 'slice' && hasLiteralBounds(call)) {
    return [];
  }
  return methodParts(sourceCode, call, { method, object: unwrapped(callee.object) });
}

function identifierParts(sourceCode: SourceCode, node: TSESTree.Identifier): Parts {
  const held = heldValue(sourceCode, node);
  return held && [held];
}

function branchParts(sourceCode: SourceCode, node: TSESTree.Node): Parts {
  if (node.type === AST_NODE_TYPES.ConditionalExpression) {
    return [node.consequent, node.alternate];
  }
  return node.type === AST_NODE_TYPES.CallExpression ? callParts(sourceCode, node) : undefined;
}

function partsOf(sourceCode: SourceCode, node: TSESTree.Node): Parts {
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return isLiteralList(node) ? [] : undefined;
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return identifierParts(sourceCode, node);
  }
  return node.type === AST_NODE_TYPES.MemberExpression
    ? memberParts(sourceCode, node)
    : branchParts(sourceCode, node);
}

export function isShortList(sourceCode: SourceCode, node: TSESTree.Node): boolean {
  const queue = [node];
  const seen = new Set<TSESTree.Node>();
  for (const current of queue) {
    const value = unwrapped(current);
    const parts = seen.has(value) ? [] : partsOf(sourceCode, value);
    if (parts === undefined) {
      return false;
    }
    seen.add(value);
    for (const part of parts) {
      queue.push(part);
    }
  }
  return true;
}
