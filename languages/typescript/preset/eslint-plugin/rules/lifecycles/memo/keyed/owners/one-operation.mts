import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { nameOf, nodesWithoutNested, type SourceCode } from '../../../../typed/node-views.mts';
import { astChildren, isFunctionNode, type FunctionNode } from '../../../scope/close-scopes.mts';

const OPERATION_NAME =
  /^(?:abortSignal|deadline|signal|transaction|trx|tx|(?:req|request)?(?:context|ctx)|req|request)$/iu;
const OPERATION_TYPE = /^(?:AbortSignal|CancellationToken)/u;
const OPERATION_SCOPE = /\bScope\.(?:Operation|REQUEST|TRANSIENT)\b/u;
const GIVEN_LATER = new Set<string>([
  AST_NODE_TYPES.TSFunctionType,
  AST_NODE_TYPES.TSMethodSignature,
  AST_NODE_TYPES.TSConstructorType,
]);

function patternOf(parameter: TSESTree.Node): TSESTree.Node {
  const named =
    parameter.type === AST_NODE_TYPES.TSParameterProperty ? parameter.parameter : parameter;
  return named.type === AST_NODE_TYPES.AssignmentPattern ? named.left : named;
}

function namesIn(pattern: TSESTree.Node): (string | undefined)[] {
  return pattern.type === AST_NODE_TYPES.ObjectPattern
    ? pattern.properties.map((property) =>
        property.type === AST_NODE_TYPES.Property ? nameOf(property.key) : undefined,
      )
    : [nameOf(pattern)];
}

function pickedKeys(type: TSESTree.TSTypeReference): string[] {
  return nameOf(type.typeName) === 'Pick'
    ? nodesWithoutNested(type, GIVEN_LATER, astChildren).flatMap((node) =>
        node.type === AST_NODE_TYPES.Literal && typeof node.value === 'string' ? [node.value] : [],
      )
    : [];
}

function namesOperation(type: TSESTree.Node): boolean {
  return (
    type.type === AST_NODE_TYPES.TSTypeReference &&
    (OPERATION_TYPE.test(String(nameOf(type.typeName))) ||
      pickedKeys(type).some((key) => OPERATION_NAME.test(key)))
  );
}

function isTypedAsOperation(pattern: TSESTree.Node): boolean {
  return (
    (pattern.type === AST_NODE_TYPES.Identifier || pattern.type === AST_NODE_TYPES.ObjectPattern) &&
    pattern.typeAnnotation !== undefined &&
    nodesWithoutNested(pattern.typeAnnotation, GIVEN_LATER, astChildren).some(namesOperation)
  );
}

export function isGivenOneOperation(maker: FunctionNode): boolean {
  return maker.params
    .map(patternOf)
    .some(
      (pattern) =>
        namesIn(pattern).some((name) => name !== undefined && OPERATION_NAME.test(name)) ||
        isTypedAsOperation(pattern),
    );
}

function constructorOf(body: TSESTree.ClassBody): FunctionNode | undefined {
  return body.body.flatMap((member) =>
    member.type === AST_NODE_TYPES.MethodDefinition &&
    member.kind === 'constructor' &&
    isFunctionNode(member.value)
      ? [member.value]
      : [],
  )[0];
}

export function isClassForOneOperation(sourceCode: SourceCode, body: TSESTree.ClassBody): boolean {
  const made = constructorOf(body);
  return (
    body.parent.decorators.some((decorator) =>
      OPERATION_SCOPE.test(sourceCode.getText(decorator)),
    ) ||
    (made !== undefined && isGivenOneOperation(made))
  );
}
