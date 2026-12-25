import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf } from '../../../typed/node-views.mts';
import { EMPTY_TYPES, LIST_TYPE_NAMES, memberKey } from '../declared-types.mts';
import { declarationAt } from '../source-modules.mts';
import { listShape, shapeOf, shapeOfAll, type Candidate, type Shape } from './candidates.mts';

type ObjectType =
  TSESTree.TSInterfaceDeclaration | TSESTree.TSIntersectionType | TSESTree.TSTypeLiteral;

const SAME_MEMBERS: ReadonlySet<string | undefined> = new Set([
  'NonNullable',
  'Omit',
  'Partial',
  'Pick',
  'Readonly',
  'Required',
]);

function namedType(candidate: Candidate, name: TSESTree.Node): Shape {
  const named = declarationAt(candidate.module, name, 'type');
  if (named === undefined) {
    return 'other';
  }
  const { module, definition } = named;
  if (definition.node.type === AST_NODE_TYPES.TSTypeAliasDeclaration) {
    return shapeOf({ ...candidate, module }, definition.node.typeAnnotation);
  }
  return definition.node.type === AST_NODE_TYPES.TSInterfaceDeclaration
    ? shapeOf({ ...candidate, module }, definition.node)
    : 'other';
}

function isSameValue({ awaited }: Candidate, name: string | undefined, count: number): boolean {
  return SAME_MEMBERS.has(name) || (name === 'Promise' && awaited && count === 1);
}

function referenceShape(
  candidate: Candidate,
  { typeName, typeArguments }: TSESTree.TSTypeReference,
): Shape {
  const name = nameOf(typeName);
  const given = typeArguments?.params ?? [];
  const [first, value] = given;
  if (LIST_TYPE_NAMES.has(name)) {
    return listShape(candidate, given);
  }
  if (name === 'Record' && value !== undefined) {
    const [step, ...steps] = candidate.steps;
    return step === undefined ? 'other' : shapeOf(candidate, value, steps);
  }
  return first !== undefined && isSameValue(candidate, name, given.length)
    ? shapeOf(candidate, first)
    : namedType(candidate, typeName);
}

function statedMembers(node: ObjectType): readonly TSESTree.TypeElement[] {
  if (node.type === AST_NODE_TYPES.TSTypeLiteral) {
    return node.members;
  }
  return node.type === AST_NODE_TYPES.TSInterfaceDeclaration ? node.body.body : [];
}

function memberTypeShape(
  candidate: Candidate,
  member: TSESTree.TypeElement,
  steps: Candidate['steps'],
): Shape {
  return member.type === AST_NODE_TYPES.TSPropertySignature ||
    member.type === AST_NODE_TYPES.TSIndexSignature
    ? shapeOf(candidate, member.typeAnnotation?.typeAnnotation, steps)
    : 'other';
}

function outerTypes(node: ObjectType): readonly TSESTree.Node[] {
  if (node.type === AST_NODE_TYPES.TSIntersectionType) {
    return node.types;
  }
  return node.type === AST_NODE_TYPES.TSInterfaceDeclaration ? node.extends : [];
}

function objectShape(candidate: Candidate, node: ObjectType): Shape {
  const [name, ...steps] = candidate.steps;
  if (typeof name !== 'string') {
    return 'other';
  }
  const stated = statedMembers(node);
  const member =
    stated.find((each) => memberKey(each) === name) ??
    stated.find(({ type }) => type === AST_NODE_TYPES.TSIndexSignature);
  return member === undefined
    ? { first: outerTypes(node).map((outer) => ({ ...candidate, node: outer })) }
    : memberTypeShape(candidate, member, steps);
}

function objectTypeShape(candidate: Candidate): Shape | undefined {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.TSInterfaceHeritage) {
    return namedType(candidate, node.expression);
  }
  return node.type === AST_NODE_TYPES.TSInterfaceDeclaration ||
    node.type === AST_NODE_TYPES.TSIntersectionType ||
    node.type === AST_NODE_TYPES.TSTypeLiteral
    ? objectShape(candidate, node)
    : undefined;
}

function markedShape(candidate: Candidate): Shape | undefined {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    return node.operator === 'readonly' ? shapeOf(candidate, node.typeAnnotation) : 'other';
  }
  return node.type === AST_NODE_TYPES.TSUnionType
    ? shapeOfAll(
        candidate,
        node.types.filter((member) => !EMPTY_TYPES.has(member.type)),
      )
    : objectTypeShape(candidate);
}

export function typeShape(candidate: Candidate): Shape | undefined {
  const { node } = candidate;
  if (node.type === AST_NODE_TYPES.TSArrayType) {
    return listShape(candidate, [node.elementType]);
  }
  if (node.type === AST_NODE_TYPES.TSTupleType) {
    return listShape(candidate, []);
  }
  return node.type === AST_NODE_TYPES.TSTypeReference
    ? referenceShape(candidate, node)
    : markedShape(candidate);
}
