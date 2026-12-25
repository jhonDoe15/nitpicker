import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { stringValue } from '../../constant-resolution.mts';
import { everyStep, type Step } from '../../steps/every-step.mts';
import { nameOf, type FileContext } from '../../../typed/node-views.mts';
import { declarationAt, type Declaration, type Place } from '../source-modules.mts';
import { elementType, writtenConstant } from './written-constants.mts';

const FIELDS = 'fields';
const VALUES = 'values';

type Goal = Place & {
  readonly wanted: typeof FIELDS | typeof VALUES;
  readonly field?: string | undefined;
};

const { DefinitionType } = TSESLint.Scope;
const MAX_STEPS = 12;
const SAME_FIELDS = new Set<string | undefined>([
  'Readonly',
  'Partial',
  'Required',
  'Pick',
  'Omit',
]);
const SAME_VALUES = new Set<string | undefined>(['Exclude', 'Extract', 'NonNullable']);
const EMPTY_TYPES = new Set<string>(['TSUndefinedKeyword', 'TSNullKeyword', 'TSNeverKeyword']);
const CLOSED_VALUES = new Set<string>([...EMPTY_TYPES, 'TSBooleanKeyword', 'TSLiteralType']);

function withoutIndex(members: readonly TSESTree.TypeElement[]): boolean {
  return members.every(({ type }) => type !== AST_NODE_TYPES.TSIndexSignature);
}

function interfaceStep(goal: Goal, node: TSESTree.TSInterfaceDeclaration): Step<Goal> {
  const { body } = node.body;
  const bases = node.extends;
  if (!withoutIndex(body) || body.length + bases.length === 0) {
    return false;
  }
  return bases.map((base) => ({ ...goal, node: base }));
}

function declaredStep(goal: Goal, { module, definition }: Declaration): Step<Goal> {
  const { node } = definition;
  if (node.type === AST_NODE_TYPES.TSTypeAliasDeclaration) {
    return [{ ...goal, module, node: node.typeAnnotation }];
  }
  if (goal.wanted === VALUES) {
    return node.type === AST_NODE_TYPES.TSEnumDeclaration;
  }
  return node.type === AST_NODE_TYPES.TSInterfaceDeclaration && [{ ...goal, module, node }];
}

function namedStep(goal: Goal, name: TSESTree.Node): Step<Goal> {
  const declaration = declarationAt(goal.module, name);
  return declaration !== undefined && declaredStep(goal, declaration);
}

function isWhole({ wanted, field }: Goal): boolean {
  return wanted === FIELDS && field === undefined;
}

function argumentStep(
  goal: Goal,
  name: string | undefined,
  argument: TSESTree.TypeNode,
): Step<Goal> {
  if (name === 'Record' && isWhole(goal)) {
    return [{ ...goal, node: argument, wanted: VALUES }];
  }
  const kept = goal.wanted === FIELDS ? SAME_FIELDS : SAME_VALUES;
  return kept.has(name) && [{ ...goal, node: argument }];
}

function referenceStep(goal: Goal, node: TSESTree.TSTypeReference): Step<Goal> {
  const argument = node.typeArguments?.params[0];
  if (argument !== undefined) {
    return argumentStep(goal, nameOf(node.typeName), argument);
  }
  const { typeName } = node;
  return typeName.type === AST_NODE_TYPES.TSQualifiedName
    ? goal.wanted === VALUES && isEnumMember(goal.module, typeName)
    : namedStep(goal, typeName);
}

function isEnumMember(module: FileContext, name: TSESTree.TSQualifiedName): boolean {
  const found = declarationAt(module, name.left);
  return found?.definition.type === DefinitionType.TSEnumName;
}

function keysOfConstant(goal: Goal, owner: TSESTree.TypeNode): Step<Goal> {
  const constant = writtenConstant(goal, owner);
  if (constant?.value?.type === AST_NODE_TYPES.ObjectExpression) {
    return constant.value.properties.every(({ type }) => type === AST_NODE_TYPES.Property);
  }
  return (
    constant?.stated !== undefined && [
      { module: constant.module, node: constant.stated, wanted: FIELDS },
    ]
  );
}

function keysStep(goal: Goal, node: TSESTree.TSTypeOperator): Step<Goal> {
  const { typeAnnotation: owner } = node;
  if (node.operator !== 'keyof' || owner === undefined) {
    return false;
  }
  return owner.type === AST_NODE_TYPES.TSTypeQuery
    ? keysOfConstant(goal, owner)
    : [{ ...goal, node: owner, wanted: FIELDS }];
}

function elementStep(goal: Goal, owner: TSESTree.TypeNode): Step<Goal> {
  const constant = writtenConstant(goal, owner);
  if (constant?.isConst === true) {
    return (
      constant.value?.type === AST_NODE_TYPES.ArrayExpression &&
      constant.value.elements.every((element) => element?.type === AST_NODE_TYPES.Literal)
    );
  }
  const element = elementType(constant?.stated);
  return (
    constant !== undefined &&
    element !== undefined && [{ module: constant.module, node: element, wanted: VALUES }]
  );
}

function accessStep(goal: Goal, node: TSESTree.TSIndexedAccessType): Step<Goal> {
  const { indexType, objectType } = node;
  if (indexType.type === AST_NODE_TYPES.TSNumberKeyword) {
    return elementStep(goal, objectType);
  }
  const field =
    indexType.type === AST_NODE_TYPES.TSLiteralType ? stringValue(indexType.literal) : undefined;
  return field !== undefined && [{ ...goal, node: objectType, wanted: FIELDS, field }];
}

function valuesStep(goal: Goal): Step<Goal> {
  const { node } = goal;
  if (node.type === AST_NODE_TYPES.TSTypeOperator) {
    return keysStep(goal, node);
  }
  if (node.type === AST_NODE_TYPES.TSTemplateLiteralType) {
    return node.types.map((part) => ({ ...goal, node: part }));
  }
  return node.type === AST_NODE_TYPES.TSIndexedAccessType
    ? accessStep(goal, node)
    : CLOSED_VALUES.has(node.type);
}

function fieldType(
  member: TSESTree.TypeElement,
  field: string | undefined,
): TSESTree.TypeNode | undefined {
  return member.type === AST_NODE_TYPES.TSPropertySignature &&
    (nameOf(member.key) ?? stringValue(member.key)) === field
    ? member.typeAnnotation?.typeAnnotation
    : undefined;
}

function membersStep(goal: Goal, members: readonly TSESTree.TypeElement[]): Step<Goal> {
  const { module, field } = goal;
  if (field === undefined) {
    return members.length > 0 && withoutIndex(members);
  }
  const types = members.map((member) => fieldType(member, field));
  const type = types.find((each) => each !== undefined);
  return type !== undefined && [{ module, node: type, wanted: VALUES }];
}

function fieldsStep(goal: Goal): Step<Goal> {
  const { node } = goal;
  if (node.type === AST_NODE_TYPES.TSInterfaceDeclaration) {
    return goal.field === undefined ? interfaceStep(goal, node) : membersStep(goal, node.body.body);
  }
  if (node.type === AST_NODE_TYPES.TSInterfaceHeritage) {
    return node.typeArguments === undefined && namedStep(goal, node.expression);
  }
  if (node.type === AST_NODE_TYPES.TSIntersectionType) {
    return node.types.map((part) => ({ ...goal, node: part }));
  }
  return node.type === AST_NODE_TYPES.TSTypeLiteral && membersStep(goal, node.members);
}

function stepOf(goal: Goal): Step<Goal> {
  const { node, wanted } = goal;
  if (node.type === AST_NODE_TYPES.TSUnionType) {
    const parts = node.types.filter(({ type }) => !EMPTY_TYPES.has(type));
    return parts.map((part) => ({ ...goal, node: part }));
  }
  if (node.type === AST_NODE_TYPES.TSTypeReference) {
    return referenceStep(goal, node);
  }
  return wanted === FIELDS ? fieldsStep(goal) : valuesStep(goal);
}

export function hasFixedFields(module: FileContext, node: TSESTree.Node): boolean {
  return everyStep<Goal>({ module, node, wanted: FIELDS }, MAX_STEPS, stepOf);
}

export function hasFixedValues(module: FileContext, node: TSESTree.Node): boolean {
  return everyStep<Goal>({ module, node, wanted: VALUES }, MAX_STEPS, stepOf);
}
