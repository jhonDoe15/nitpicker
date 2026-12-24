import {
  AST_NODE_TYPES,
  type ParserServicesWithTypeInformation,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { hasTypeInformation } from '../promises/cannot-reject.mts';
import { ts } from '../typed/typescript-views.mts';
import {
  hasSameSignature,
  inheritsMember,
  isAsync,
  isVoidResult,
  targetDeclaration,
  visibilityOf,
} from './forwarding-signatures.mts';
import { isReassigned, propertyName, type WrittenNames } from './aliases/written-names.mts';

type Method = TSESTree.MethodDefinition & { readonly value: TSESTree.FunctionExpression };
type ThisMethodCall = TSESTree.CallExpression & {
  readonly callee: TSESTree.MemberExpressionNonComputedName;
};
type MessageId = 'forwardingMethodAlias' | 'forwardingMethodRename';
type Docs = { readonly requiresTypeChecking: boolean };
type Match = {
  readonly member: Method;
  readonly classNode: TSESTree.ClassDeclaration;
  readonly call: ThisMethodCall;
};
type Declarations = {
  readonly own: TypeScript.MethodDeclaration;
  readonly target: TypeScript.MethodDeclaration;
};
type Program = {
  readonly services: ParserServicesWithTypeInformation;
  readonly checker: TypeScript.TypeChecker;
  readonly writtenNames: WrittenNames;
};

const PUBLISHED_NAMES = new Set<string | undefined>(['of', 'from']);

function keyName(member: TSESTree.MethodDefinition): string | undefined {
  const { key } = member;
  if (key.type === AST_NODE_TYPES.PrivateIdentifier) {
    return `#${key.name}`;
  }
  if (key.type === AST_NODE_TYPES.Literal) {
    return String(key.value);
  }
  return key.type === AST_NODE_TYPES.Identifier ? key.name : undefined;
}

function soleStatement(fn: TSESTree.FunctionExpression): TSESTree.Statement | undefined {
  const [only, ...rest] = fn.body.body;
  return rest.length === 0 ? only : undefined;
}

function statementValue(statement: TSESTree.Statement | undefined): TSESTree.Node | undefined {
  if (statement?.type === AST_NODE_TYPES.ReturnStatement) {
    return statement.argument ?? undefined;
  }
  return statement?.type === AST_NODE_TYPES.ExpressionStatement ? statement.expression : undefined;
}

function forwardedValue(fn: TSESTree.FunctionExpression): TSESTree.Node | undefined {
  const statement = soleStatement(fn);
  const value = statementValue(statement);
  if (!fn.async) {
    return value;
  }
  const awaited = value?.type === AST_NODE_TYPES.AwaitExpression ? value.argument : undefined;
  if (statement?.type === AST_NODE_TYPES.ExpressionStatement && awaited === undefined) {
    return undefined;
  }
  return awaited ?? value;
}

function forwardedCall(fn: TSESTree.FunctionExpression): TSESTree.CallExpression | undefined {
  const value = forwardedValue(fn);
  return value?.type === AST_NODE_TYPES.CallExpression ? value : undefined;
}

function isPassedUnchanged(
  param: TSESTree.Parameter,
  argument: TSESTree.CallExpressionArgument,
): boolean {
  const own = param.type === AST_NODE_TYPES.RestElement ? param.argument : param;
  const passed = argument.type === AST_NODE_TYPES.SpreadElement ? argument.argument : argument;
  return (
    (param.type === AST_NODE_TYPES.RestElement) ===
      (argument.type === AST_NODE_TYPES.SpreadElement) &&
    own.type === AST_NODE_TYPES.Identifier &&
    own.name !== 'this' &&
    passed.type === AST_NODE_TYPES.Identifier &&
    passed.name === own.name
  );
}

function forwardsOwnParameters(
  fn: TSESTree.FunctionExpression,
  call: TSESTree.CallExpression,
): boolean {
  return (
    fn.params.length > 0 &&
    fn.params.length === call.arguments.length &&
    fn.params.every((param, index) => {
      const argument = call.arguments[index];
      return argument !== undefined && isPassedUnchanged(param, argument);
    })
  );
}

function isThisMethodCall(call: TSESTree.CallExpression): call is ThisMethodCall {
  const { callee } = call;
  return (
    !call.optional &&
    !call.typeArguments &&
    callee.type === AST_NODE_TYPES.MemberExpression &&
    !callee.computed &&
    !callee.optional &&
    callee.object.type === AST_NODE_TYPES.ThisExpression
  );
}

function hasCallableName(member: TSESTree.MethodDefinition): boolean {
  const name = keyName(member);
  return name !== undefined && !PUBLISHED_NAMES.has(name);
}

function hasPlainSignature(fn: TSESTree.MethodDefinition['value']): boolean {
  return (
    fn.type === AST_NODE_TYPES.FunctionExpression &&
    !fn.generator &&
    !fn.typeParameters &&
    !fn.params.some((param) => param.decorators.length > 0)
  );
}

function isCandidate(member: TSESTree.MethodDefinition): member is Method {
  return (
    member.kind === 'method' &&
    !member.computed &&
    !member.override &&
    member.decorators.length === 0 &&
    hasCallableName(member) &&
    hasPlainSignature(member.value)
  );
}

function aliasCall(member: Method): ThisMethodCall | undefined {
  const call = forwardedCall(member.value);
  return call !== undefined && isThisMethodCall(call) && forwardsOwnParameters(member.value, call)
    ? call
    : undefined;
}

function calleeName(call: ThisMethodCall): string {
  return propertyName(call.callee.property);
}

function isMethod(element: TSESTree.ClassElement): element is TSESTree.MethodDefinition {
  return element.type === AST_NODE_TYPES.MethodDefinition;
}

function isLaterOfMutual(
  classNode: TSESTree.ClassDeclaration,
  member: Method,
  call: ThisMethodCall,
): boolean {
  const back = classNode.body.body
    .filter(isMethod)
    .find((other) => keyName(other) === calleeName(call));
  const backCall = back !== undefined && isCandidate(back) ? aliasCall(back) : undefined;
  return (
    back === undefined ||
    backCall === undefined ||
    calleeName(backCall) !== keyName(member) ||
    back.range[0] < member.range[0]
  );
}

function keepsResult(
  checker: Program['checker'],
  { member }: Match,
  own: Declarations['own'],
): boolean {
  return (
    member.value.body.body[0]?.type === AST_NODE_TYPES.ReturnStatement || isVoidResult(checker, own)
  );
}

function isBehaviourPreserved(
  { checker, writtenNames }: Program,
  match: Match,
  { own, target }: Declarations,
): boolean {
  const { member, classNode, call } = match;
  return (
    !(member.value.async && !isAsync(target)) &&
    keepsResult(checker, match, own) &&
    hasSameSignature(checker, own, target) &&
    ts.getJSDocDeprecatedTag(own) === undefined &&
    isLaterOfMutual(classNode, member, call) &&
    !isReassigned(writtenNames, classNode, [keyName(member), calleeName(call)])
  );
}

function aliasVerdict(program: Program, match: Match): { readonly rename: boolean } | undefined {
  const { services, checker } = program;
  const { member, classNode, call } = match;
  const name = keyName(member);
  const tsClass = services.esTreeNodeToTSNodeMap.get(classNode);
  const own = services.esTreeNodeToTSNodeMap.get(member);
  const target = targetDeclaration(services, call.callee.property, tsClass);
  const overloaded = classNode.body.body
    .filter(isMethod)
    .filter((other) => keyName(other) === name);
  const isAlias =
    ts.isMethodDeclaration(own) &&
    target !== undefined &&
    target !== own &&
    overloaded.length === 1 &&
    isBehaviourPreserved(program, match, { own, target }) &&
    name !== undefined &&
    !inheritsMember(checker, tsClass, name);
  return isAlias ? { rename: visibilityOf(own) < visibilityOf(target) } : undefined;
}

export const rule: TSESLint.RuleModule<MessageId, [], Docs> = {
  meta: {
    type: 'suggestion',
    docs: {
      description:
        'Disallow a method that only forwards its parameters to another method of its class',
      requiresTypeChecking: true,
    },
    schema: [],
    messages: {
      forwardingMethodAlias:
        '`{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Call `{{ target }}` directly and delete `{{ name }}`.',
      forwardingMethodRename:
        '`{{ name }}` only forwards its parameters to `{{ target }}` and has the same parameter and return types. Rename `{{ target }}` to `{{ name }}` and delete the alias.',
    },
  },
  create(context) {
    const services = context.sourceCode.parserServices;
    if (!hasTypeInformation(services)) {
      return {};
    }
    const program = {
      services,
      checker: services.program.getTypeChecker(),
      writtenNames: new WeakMap(),
    };

    return {
      MethodDefinition(member) {
        const classNode = member.parent.parent;
        if (classNode.type !== AST_NODE_TYPES.ClassDeclaration || !isCandidate(member)) {
          return;
        }
        const call = aliasCall(member);
        const verdict =
          call === undefined ? undefined : aliasVerdict(program, { member, classNode, call });
        if (call !== undefined && verdict !== undefined) {
          context.report({
            node: member.key,
            messageId: verdict.rename ? 'forwardingMethodRename' : 'forwardingMethodAlias',
            data: { name: keyName(member), target: calleeName(call) },
          });
        }
      },
    };
  },
};
