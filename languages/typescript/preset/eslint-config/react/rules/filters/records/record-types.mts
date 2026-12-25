import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import type { Rule, Scope } from 'eslint';
import { lastOf } from '../../../../../../../../shared/lists/lists.mts';
import { isNode } from '../../../../../eslint-plugin/rules/typed/node-views.mts';
import { chainOf } from '../../../../../../../../shared/traversal.mts';

type Node = TSESTree.Node;
type Callback = TSESTree.ArrowFunctionExpression | TSESTree.FunctionExpression;
type TypeNode = TSESTree.TypeNode;
type Program = TSESTree.Program;
type Declaration = TSESTree.TSTypeAliasDeclaration | TSESTree.TSInterfaceDeclaration;
export type SourceContext = Pick<Rule.RuleContext, 'sourceCode'>;

export const appendingMethods: ReadonlySet<string> = new Set(['push', 'unshift']);
const arrayTypeNames = new Set(['Array', 'ReadonlyArray']);

function declarationNamed(program: Program, name: string): Declaration | undefined {
  for (const statement of program.body) {
    const declaration =
      statement.type === AST_NODE_TYPES.ExportNamedDeclaration ? statement.declaration : statement;
    if (
      (declaration?.type === AST_NODE_TYPES.TSTypeAliasDeclaration ||
        declaration?.type === AST_NODE_TYPES.TSInterfaceDeclaration) &&
      declaration.id.name === name
    ) {
      return declaration;
    }
  }
  return undefined;
}

function referencedName(type: TypeNode): string | undefined {
  return type.type === AST_NODE_TYPES.TSTypeReference &&
    type.typeName.type === AST_NODE_TYPES.Identifier
    ? type.typeName.name
    : undefined;
}

function unwrapped(program: Program, type: TypeNode): TypeNode | undefined {
  if (type.type === AST_NODE_TYPES.TSTypeOperator) {
    return type.typeAnnotation;
  }
  const name = referencedName(type);
  const declaration = name === undefined ? undefined : declarationNamed(program, name);
  return declaration?.type === AST_NODE_TYPES.TSTypeAliasDeclaration
    ? declaration.typeAnnotation
    : undefined;
}

function resolved(program: Program, type: TypeNode): TypeNode {
  const seen = new Set<TypeNode>();
  const steps = chainOf(type, (step) => {
    if (seen.has(step)) {
      return undefined;
    }
    seen.add(step);
    return unwrapped(program, step);
  });
  return steps.reduce((_last, step) => step, type);
}

function isTupleType(program: Program, type: TypeNode | undefined): boolean {
  return type !== undefined && resolved(program, type).type === AST_NODE_TYPES.TSTupleType;
}

function isTupleListType(program: Program, type: TypeNode | undefined): boolean {
  if (type === undefined) {
    return false;
  }
  const list = resolved(program, type);
  if (list.type === AST_NODE_TYPES.TSArrayType) {
    return isTupleType(program, list.elementType);
  }
  const name = referencedName(list);
  return (
    list.type === AST_NODE_TYPES.TSTypeReference &&
    name !== undefined &&
    arrayTypeNames.has(name) &&
    isTupleType(program, list.typeArguments?.params[0])
  );
}

function membersOf(program: Program, type: TypeNode): readonly TSESTree.TypeElement[] {
  const target = resolved(program, type);
  if (target.type === AST_NODE_TYPES.TSTypeLiteral) {
    return target.members;
  }
  const name = referencedName(target);
  const declaration = name === undefined ? undefined : declarationNamed(program, name);
  return declaration?.type === AST_NODE_TYPES.TSInterfaceDeclaration ? declaration.body.body : [];
}

function keyName(key: Node, computed: boolean): string | undefined {
  if (key.type === AST_NODE_TYPES.Identifier && !computed) {
    return key.name;
  }
  return key.type === AST_NODE_TYPES.Literal && typeof key.value === 'string'
    ? key.value
    : undefined;
}

function memberType(
  program: Program,
  type: TypeNode | undefined,
  key: string | undefined,
): TypeNode | undefined {
  if (type === undefined || key === undefined) {
    return undefined;
  }
  const member = membersOf(program, type).find(
    (candidate) =>
      candidate.type === AST_NODE_TYPES.TSPropertySignature &&
      keyName(candidate.key, candidate.computed) === key,
  );
  return member?.type === AST_NODE_TYPES.TSPropertySignature
    ? member.typeAnnotation?.typeAnnotation
    : undefined;
}

function assertedType(parent: Node | undefined): TypeNode | undefined {
  return parent?.type === AST_NODE_TYPES.TSAsExpression ||
    parent?.type === AST_NODE_TYPES.TSSatisfiesExpression
    ? parent.typeAnnotation
    : undefined;
}

function declaredType(node: Node): TypeNode | undefined {
  const { parent } = node;
  if (parent?.type === AST_NODE_TYPES.VariableDeclarator && parent.init === node) {
    return parent.id.typeAnnotation?.typeAnnotation;
  }
  return assertedType(parent);
}

function fieldOf(node: Node, holder: AST_NODE_TYPES): TSESTree.Property | undefined {
  const { parent } = node;
  return parent?.type === AST_NODE_TYPES.Property &&
    parent.value === node &&
    parent.parent.type === holder
    ? parent
    : undefined;
}

function typeThroughFields(
  program: Program,
  fields: readonly TSESTree.Property[],
  outer: TypeNode | undefined,
): TypeNode | undefined {
  return fields.reduceRight<TypeNode | undefined>(
    (type, field) => memberType(program, type, keyName(field.key, field.computed)),
    outer,
  );
}

function expectedType(program: Program, value: Node): TypeNode | undefined {
  const holders = chainOf<Node>(value, (node) =>
    declaredType(node) === undefined
      ? fieldOf(node, AST_NODE_TYPES.ObjectExpression)?.parent
      : undefined,
  );
  const outermost = lastOf(holders, value);
  const fields = holders.flatMap((node) => fieldOf(node, AST_NODE_TYPES.ObjectExpression) ?? []);
  return typeThroughFields(program, fields.slice(0, holders.length - 1), declaredType(outermost));
}

function annotationOf(binding: Node): TypeNode | undefined {
  return binding.type === AST_NODE_TYPES.Identifier || binding.type === AST_NODE_TYPES.ObjectPattern
    ? binding.typeAnnotation?.typeAnnotation
    : undefined;
}

function enclosingPattern(binding: Node): Node | undefined {
  const { parent } = binding;
  if (parent?.type === AST_NODE_TYPES.AssignmentPattern && parent.left === binding) {
    return parent;
  }
  return fieldOf(binding, AST_NODE_TYPES.ObjectPattern)?.parent;
}

function bindingType(program: Program, binding: Node): TypeNode | undefined {
  const steps = chainOf<Node>(binding, (node) =>
    annotationOf(node) === undefined ? enclosingPattern(node) : undefined,
  );
  const outermost = lastOf(steps, binding);
  const fields = steps
    .slice(0, -1)
    .flatMap((node) => fieldOf(node, AST_NODE_TYPES.ObjectPattern) ?? []);
  return typeThroughFields(program, fields, annotationOf(outermost));
}

function isConstAssertion(node: Node | undefined): boolean {
  return (
    node?.type === AST_NODE_TYPES.TSAsExpression && referencedName(node.typeAnnotation) === 'const'
  );
}

function literalHolder(node: Node): Node | undefined {
  const { parent } = node;
  if (parent?.type === AST_NODE_TYPES.ArrayExpression) {
    return parent;
  }
  return parent?.type === AST_NODE_TYPES.Property &&
    parent.value === node &&
    parent.parent.type === AST_NODE_TYPES.ObjectExpression
    ? parent.parent
    : undefined;
}

function isConstAssertedItem(array: TSESTree.ArrayExpression): boolean {
  const outermost = lastOf(chainOf<Node>(array, literalHolder), array);
  return array.parent.type === AST_NODE_TYPES.ArrayExpression && isConstAssertion(outermost.parent);
}

export function isJsxChild(node: Node): boolean {
  const { parent } = node;
  return (
    parent?.type === AST_NODE_TYPES.JSXExpressionContainer &&
    parent.parent.type !== AST_NODE_TYPES.JSXAttribute
  );
}

export function callbackOf(array: TSESTree.ArrayExpression): Node | undefined {
  const { parent } = array;
  if (parent.type === AST_NODE_TYPES.ArrowFunctionExpression && parent.body === array) {
    return parent;
  }
  const body = parent.type === AST_NODE_TYPES.ReturnStatement ? parent.parent : undefined;
  return body?.type === AST_NODE_TYPES.BlockStatement ? body.parent : undefined;
}

function isCallbackArgument(callback: Node | undefined): callback is Callback {
  return (
    (callback?.type === AST_NODE_TYPES.ArrowFunctionExpression ||
      callback?.type === AST_NODE_TYPES.FunctionExpression) &&
    callback.parent.type === AST_NODE_TYPES.CallExpression &&
    callback.parent.arguments.includes(callback) &&
    !isJsxChild(callback.parent)
  );
}

function returnsTuples(program: Program, array: TSESTree.ArrayExpression): boolean {
  const callback = callbackOf(array);
  return isCallbackArgument(callback) && isTupleType(program, callback.returnType?.typeAnnotation);
}

function programNode(program: unknown): Program {
  if (!isNode(program) || program.type !== AST_NODE_TYPES.Program) {
    throw new TypeError('The source has no program node.');
  }
  return program;
}

function bindingOf(context: SourceContext, name: TSESTree.Identifier): Node | undefined {
  const scopes = chainOf<Scope.Scope>(
    context.sourceCode.getScope(name),
    (scope) => scope.upper ?? undefined,
  );
  const variable = scopes.map((scope) => scope.set.get(name.name)).find(Boolean);
  const binding = variable?.defs[0]?.name;
  return isNode(binding) ? binding : undefined;
}

function appendedList(context: SourceContext, callee: TSESTree.Expression): Node | undefined {
  if (
    callee.type !== AST_NODE_TYPES.MemberExpression ||
    callee.computed ||
    callee.property.type !== AST_NODE_TYPES.Identifier ||
    !appendingMethods.has(callee.property.name) ||
    callee.object.type !== AST_NODE_TYPES.Identifier
  ) {
    return undefined;
  }
  return bindingOf(context, callee.object);
}

function isAppendedTuple(
  context: SourceContext,
  program: Program,
  array: TSESTree.ArrayExpression,
): boolean {
  const { parent } = array;
  if (parent.type !== AST_NODE_TYPES.CallExpression || !parent.arguments.includes(array)) {
    return false;
  }
  const list = appendedList(context, parent.callee);
  return list !== undefined && isTupleListType(program, bindingType(program, list));
}

export function isTupleTyped(context: SourceContext, array: TSESTree.ArrayExpression): boolean {
  const program = programNode(context.sourceCode.ast);
  const { parent } = array;
  return (
    isTupleType(program, expectedType(program, array)) ||
    (parent.type === AST_NODE_TYPES.ArrayExpression &&
      isTupleListType(program, expectedType(program, parent))) ||
    isConstAssertedItem(array) ||
    returnsTuples(program, array) ||
    isAppendedTuple(context, program, array)
  );
}
