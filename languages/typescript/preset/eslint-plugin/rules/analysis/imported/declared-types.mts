import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, type FileContext } from '../../typed/node-views.mts';
import { isFunctionNode } from '../constant-resolution.mts';
import { constantValue, declarationAt, declarationOf, type Place } from './source-modules.mts';

const ELEMENT = Symbol('element');
const MAX_STEPS = 50;
export const LIST_TYPE_NAMES = new Set(['Array', 'ReadonlyArray']);
export const EMPTY_TYPES = new Set<string>(['TSUndefinedKeyword', 'TSNullKeyword']);

const MAX_PARTS = 200;
const OBJECT_TYPES = new Set<string>([
  'TSInterfaceDeclaration',
  'TSIntersectionType',
  'TSTypeLiteral',
]);
const MEMBER_TYPES = new Set<string>([
  'TSCallSignatureDeclaration',
  'TSConstructSignatureDeclaration',
  'TSIndexSignature',
  'TSMethodSignature',
  'TSPropertySignature',
]);

type Step = string | typeof ELEMENT;
type Route = Place & { readonly steps: readonly Step[] };

type Member = Place & { readonly node: TSESTree.TypeElement };
export type DeclaredType =
  { readonly package: string } | { readonly members: readonly TSESTree.TypeElement[] };

function keyOf(node: {
  readonly key: TSESTree.Node;
  readonly computed: boolean;
}): string | undefined {
  if (node.computed) {
    return undefined;
  }
  return node.key.type === AST_NODE_TYPES.Literal ? String(node.key.value) : nameOf(node.key);
}

function memberStep(node: TSESTree.MemberExpression): Step | undefined {
  if (!node.computed) {
    return nameOf(node.property);
  }
  const { property } = node;
  return property.type === AST_NODE_TYPES.Literal && typeof property.value === 'number'
    ? ELEMENT
    : undefined;
}

function toward(route: Route, step: Step | undefined, node: TSESTree.Node): Route | undefined {
  return step === undefined ? undefined : { ...route, node, steps: [step, ...route.steps] };
}

function declaratorRoute(route: Route, declarator: TSESTree.VariableDeclarator): Route | undefined {
  const loop = declarator.parent.parent;
  if (loop.type === AST_NODE_TYPES.ForOfStatement && loop.left === declarator.parent) {
    return loop.await ? undefined : toward(route, ELEMENT, loop.right);
  }
  return declarator.init === null ? undefined : { ...route, node: declarator.init };
}

function nameRoute(route: Route, identifier: TSESTree.Identifier): Route | undefined {
  const declaration = declarationAt(route.module, identifier);
  return (
    declaration &&
    patternRoute({ ...route, module: declaration.module, node: declaration.definition.name })
  );
}

function patternRoute(route: Route): Route | undefined {
  const { node } = route;
  if (
    (node.type === AST_NODE_TYPES.Identifier ||
      node.type === AST_NODE_TYPES.ObjectPattern ||
      node.type === AST_NODE_TYPES.ArrayPattern) &&
    node.typeAnnotation !== undefined
  ) {
    return { ...route, node: node.typeAnnotation.typeAnnotation };
  }
  const { parent } = node;
  switch (parent?.type) {
    case AST_NODE_TYPES.AssignmentPattern:
      return { ...route, node: parent };
    case AST_NODE_TYPES.Property:
      return toward(route, keyOf(parent), parent.parent);
    case AST_NODE_TYPES.ArrayPattern:
      return toward(route, ELEMENT, parent);
    case AST_NODE_TYPES.VariableDeclarator:
      return declaratorRoute(route, parent);
    default:
      return undefined;
  }
}

function callRoute(route: Route, call: TSESTree.CallExpression): Route | undefined {
  const declaration = declarationAt(route.module, call.callee);
  if (declaration === undefined) {
    return undefined;
  }
  const { node } = declaration.definition;
  const called = isFunctionNode(node) ? node : constantValue(declaration);
  return isFunctionNode(called) && called.returnType !== undefined
    ? { ...route, module: declaration.module, node: called.returnType.typeAnnotation }
    : undefined;
}

function listRoute(route: Route, { elements }: TSESTree.ArrayExpression): Route | undefined {
  const [element, ...others] = elements;
  const single = others.length === 0 && route.steps[0] === ELEMENT ? element : undefined;
  return single === null || single === undefined || single.type === AST_NODE_TYPES.SpreadElement
    ? undefined
    : { ...route, node: single, steps: route.steps.slice(1) };
}

function referenceRoute(route: Route, type: TSESTree.TSTypeReference): Route | undefined {
  const name = nameOf(type.typeName) ?? '';
  const [argument] = type.typeArguments?.params ?? [];
  if (argument !== undefined && name === 'Readonly') {
    return { ...route, node: argument };
  }
  if (argument !== undefined && LIST_TYPE_NAMES.has(name)) {
    return listTypeRoute(route, argument);
  }
  const declaration = declarationAt(route.module, type.typeName);
  if (declaration === undefined) {
    return undefined;
  }
  const declared = declaration.definition.node;
  if (declared.type === AST_NODE_TYPES.TSTypeAliasDeclaration) {
    return { ...route, module: declaration.module, node: declared.typeAnnotation };
  }
  return declared.type === AST_NODE_TYPES.TSInterfaceDeclaration
    ? { ...route, module: declaration.module, node: declared }
    : undefined;
}

function listTypeRoute(route: Route, element: TSESTree.TypeNode): Route | undefined {
  return route.steps[0] === ELEMENT
    ? { ...route, node: element, steps: route.steps.slice(1) }
    : undefined;
}

function unionRoute(route: Route, { types }: TSESTree.TSUnionType): Route | undefined {
  const [value, ...others] = types.filter((member) => !EMPTY_TYPES.has(member.type));
  return value === undefined || others.length > 0 ? undefined : { ...route, node: value };
}

function isConstAssertion({ typeAnnotation }: TSESTree.TSAsExpression): boolean {
  return (
    typeAnnotation.type === AST_NODE_TYPES.TSTypeReference &&
    nameOf(typeAnnotation.typeName) === 'const'
  );
}

function nextRoute(route: Route): Route | undefined {
  const { node } = route;
  switch (node.type) {
    case AST_NODE_TYPES.TSArrayType:
      return listTypeRoute(route, node.elementType);
    case AST_NODE_TYPES.TSTypeOperator:
      return node.operator === 'readonly' && node.typeAnnotation !== undefined
        ? { ...route, node: node.typeAnnotation }
        : undefined;
    case AST_NODE_TYPES.TSUnionType:
      return unionRoute(route, node);
    case AST_NODE_TYPES.TSTypeReference:
      return referenceRoute(route, node);
    case AST_NODE_TYPES.ArrayExpression:
      return listRoute(route, node);
    case AST_NODE_TYPES.CallExpression:
      return callRoute(route, node);
    case AST_NODE_TYPES.MemberExpression:
      return toward(route, memberStep(node), node.object);
    case AST_NODE_TYPES.Identifier:
      return nameRoute(route, node);
    case AST_NODE_TYPES.ArrayPattern:
    case AST_NODE_TYPES.AssignmentPattern:
    case AST_NODE_TYPES.ObjectPattern:
      return patternRoute(route);
    case AST_NODE_TYPES.TSAsExpression:
      return { ...route, node: isConstAssertion(node) ? node.expression : node.typeAnnotation };
    case AST_NODE_TYPES.ChainExpression:
    case AST_NODE_TYPES.TSNonNullExpression:
    case AST_NODE_TYPES.TSSatisfiesExpression:
      return { ...route, node: node.expression };
    default:
      return undefined;
  }
}

function partsOf({ node }: Place): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.TSIntersectionType) {
    return node.types;
  }
  if (node.type === AST_NODE_TYPES.TSInterfaceDeclaration) {
    return node.extends.length === 0 ? node.body.body : undefined;
  }
  return node.type === AST_NODE_TYPES.TSTypeLiteral ? node.members : undefined;
}

function isMember(place: Place): place is Member {
  return MEMBER_TYPES.has(place.node.type);
}

function isObjectType({ type }: TSESTree.Node): boolean {
  return OBJECT_TYPES.has(type);
}

function membersOf(place: Place): Member[] | undefined {
  const pending: Route[] = [{ ...place, steps: [] }];
  const members: Member[] = [];
  for (const route of pending) {
    if (isMember(route)) {
      members.push(route);
      continue;
    }
    const parts = isObjectType(route.node)
      ? partsOf(route)?.map((node) => ({ ...route, node }))
      : [nextRoute(route)];
    if (parts === undefined || pending.length > MAX_PARTS) {
      return undefined;
    }
    for (const part of parts) {
      if (part === undefined) {
        return undefined;
      }
      pending.push(part);
    }
  }
  return members;
}

export function memberKey(member: TSESTree.TypeElement): string | undefined {
  return member.type === AST_NODE_TYPES.TSPropertySignature ||
    member.type === AST_NODE_TYPES.TSMethodSignature
    ? keyOf(member)
    : undefined;
}

function memberRoute(route: Route, members: readonly Member[]): Route | undefined {
  const [name, ...steps] = route.steps;
  const member = members.find(({ node }) => memberKey(node) === name);
  return member?.node.type === AST_NODE_TYPES.TSPropertySignature &&
    member.node.typeAnnotation !== undefined
    ? { module: member.module, node: member.node.typeAnnotation.typeAnnotation, steps }
    : undefined;
}

function packageOf({ module, node, steps }: Route): string | undefined {
  if (
    steps.length > 0 ||
    node.type !== AST_NODE_TYPES.TSTypeReference ||
    node.typeName.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  const declared = declarationOf(module, node.typeName);
  return declared !== undefined && 'package' in declared ? declared.package : undefined;
}

export function declaredTypeOf(
  module: FileContext,
  expression: TSESTree.Node,
): DeclaredType | undefined {
  let route: Route | undefined = { module, node: expression, steps: [] };
  for (let step = 0; step < MAX_STEPS && route !== undefined; step += 1) {
    const from = packageOf(route);
    if (from !== undefined) {
      return { package: from };
    }
    if (isObjectType(route.node)) {
      const members = membersOf(route);
      if (members === undefined || route.steps.length === 0) {
        return members && { members: members.map(({ node }) => node) };
      }
      route = memberRoute(route, members);
    } else {
      route = nextRoute(route);
    }
  }
  return undefined;
}
