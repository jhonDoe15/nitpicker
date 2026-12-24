import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { nameOf, type FileContext } from '../../typed/node-views.mts';
import { isFunctionNode } from '../constant-resolution.mts';
import { ELEMENT, isConstAssertion, keyOf, memberStep, type Step } from './member-steps.mts';
import { constantValue, declarationAt, declarationOf, type Place } from './source-modules.mts';

const MAX_STEPS = 50;
export const LIST_TYPE_NAMES: ReadonlySet<string | undefined> = new Set(['Array', 'ReadonlyArray']);
export const EMPTY_TYPES: ReadonlySet<string> = new Set(['TSUndefinedKeyword', 'TSNullKeyword']);

const PATTERNS = new Set<string>(['ArrayPattern', 'AssignmentPattern', 'ObjectPattern']);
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

type Route = Place & { readonly steps: readonly Step[] };

type ObjectType =
  TSESTree.TSInterfaceDeclaration | TSESTree.TSIntersectionType | TSESTree.TSTypeLiteral;
type Member = Place & { readonly node: TSESTree.TypeElement };
export type DeclaredType =
  { readonly package: string } | { readonly members: readonly TSESTree.TypeElement[] };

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

function annotationOf(node: TSESTree.Node): TSESTree.TypeNode | undefined {
  return node.type === AST_NODE_TYPES.Identifier ||
    node.type === AST_NODE_TYPES.ObjectPattern ||
    node.type === AST_NODE_TYPES.ArrayPattern
    ? node.typeAnnotation?.typeAnnotation
    : undefined;
}

function holderRoute(route: Route, holder: TSESTree.Node): Route | undefined {
  if (holder.type === AST_NODE_TYPES.AssignmentPattern) {
    return { ...route, node: holder };
  }
  if (holder.type === AST_NODE_TYPES.Property) {
    return toward(route, keyOf(holder), holder.parent);
  }
  if (holder.type === AST_NODE_TYPES.ArrayPattern) {
    return toward(route, ELEMENT, holder);
  }
  return holder.type === AST_NODE_TYPES.VariableDeclarator
    ? declaratorRoute(route, holder)
    : undefined;
}

function patternRoute(route: Route): Route | undefined {
  const { parent } = route.node;
  const annotation = annotationOf(route.node);
  return annotation === undefined
    ? parent && holderRoute(route, parent)
    : { ...route, node: annotation };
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

function declaredRoute(route: Route, name: TSESTree.EntityName): Route | undefined {
  const declaration = declarationAt(route.module, name);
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

function referenceRoute(
  route: Route,
  { typeName, typeArguments }: TSESTree.TSTypeReference,
): Route | undefined {
  const name = nameOf(typeName);
  const argument = typeArguments?.params[0];
  if (argument !== undefined && name === 'Readonly') {
    return { ...route, node: argument };
  }
  return argument !== undefined && LIST_TYPE_NAMES.has(name)
    ? listTypeRoute(route, argument)
    : declaredRoute(route, typeName);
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

function typeRoute(route: Route): Route | undefined {
  const { node } = route;
  if (node.type === AST_NODE_TYPES.TSArrayType) {
    return listTypeRoute(route, node.elementType);
  }
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    return node.operator === 'readonly' && node.typeAnnotation !== undefined
      ? { ...route, node: node.typeAnnotation }
      : undefined;
  }
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    return unionRoute(route, node);
  }
  return node.type === AST_NODE_TYPES.TSTypeReference ? referenceRoute(route, node) : undefined;
}

function wrappedRoute(route: Route): Route | undefined {
  const { node } = route;
  if (node.type === AST_NODE_TYPES.TSAsExpression) {
    return { ...route, node: isConstAssertion(node) ? node.expression : node.typeAnnotation };
  }
  return node.type === AST_NODE_TYPES.ChainExpression ||
    node.type === AST_NODE_TYPES.TSNonNullExpression ||
    node.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? { ...route, node: node.expression }
    : undefined;
}

function valueRoute(route: Route): Route | undefined {
  const { node } = route;
  if (node.type === AST_NODE_TYPES.ArrayExpression) {
    return listRoute(route, node);
  }
  if (node.type === AST_NODE_TYPES.CallExpression) {
    return callRoute(route, node);
  }
  if (node.type === AST_NODE_TYPES.MemberExpression) {
    return toward(route, memberStep(node), node.object);
  }
  if (node.type === AST_NODE_TYPES.Identifier) {
    return nameRoute(route, node);
  }
  return PATTERNS.has(node.type) ? patternRoute(route) : wrappedRoute(route);
}

function nextRoute(route: Route): Route | undefined {
  return typeRoute(route) ?? valueRoute(route);
}

function partsOf(node: ObjectType): readonly TSESTree.Node[] | undefined {
  if (node.type === AST_NODE_TYPES.TSIntersectionType) {
    return node.types;
  }
  if (node.type === AST_NODE_TYPES.TSTypeLiteral) {
    return node.members;
  }
  return node.extends.length === 0 ? node.body.body : undefined;
}

function isMember<Held extends Place>(place: Held): place is Held & Member {
  return MEMBER_TYPES.has(place.node.type);
}

function isObjectType(node: TSESTree.Node): node is ObjectType {
  return OBJECT_TYPES.has(node.type);
}

function partRoutes(route: Route): Route[] | undefined {
  if (isObjectType(route.node)) {
    return partsOf(route.node)?.map((node) => ({ ...route, node }));
  }
  const next = nextRoute(route);
  return next && [next];
}

function membersOf(place: Place): Member[] | undefined {
  const pending: Route[] = [{ ...place, steps: [] }];
  for (const route of pending) {
    const parts = isMember(route) ? [] : partRoutes(route);
    if (parts === undefined || pending.length > MAX_PARTS) {
      return undefined;
    }
    appendAll(pending, parts);
  }
  return pending.filter(isMember);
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

type Stage = { readonly found: DeclaredType } | { readonly next: Route | undefined };

function stageOf(route: Route): Stage {
  const from = packageOf(route);
  if (from !== undefined) {
    return { found: { package: from } };
  }
  if (!isObjectType(route.node)) {
    return { next: nextRoute(route) };
  }
  const members = membersOf(route);
  if (members === undefined) {
    return { next: undefined };
  }
  return route.steps.length === 0
    ? { found: { members: members.map(({ node }) => node) } }
    : { next: memberRoute(route, members) };
}

export function declaredTypeOf(
  module: FileContext,
  expression: TSESTree.Node,
): DeclaredType | undefined {
  const routes: Route[] = [{ module, node: expression, steps: [] }];
  for (const route of routes) {
    const stage = stageOf(route);
    if ('found' in stage) {
      return stage.found;
    }
    if (stage.next !== undefined && routes.length < MAX_STEPS) {
      routes.push(stage.next);
    }
  }
  return undefined;
}
