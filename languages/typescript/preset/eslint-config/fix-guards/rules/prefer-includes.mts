import {
  AST_NODE_TYPES,
  type ParserServicesWithTypeInformation,
  type TSESTree,
} from '@typescript-eslint/utils';
import type TypeScript from 'typescript';
import { everyResolvedPart, ts } from '../../../eslint-plugin/rules/typed/typescript-views.mts';
import {
  demoted,
  reportedNode,
  type Descriptor,
  type FixGuard,
  type GuardContext,
} from '../guard-types.mts';

const SAME_UNDER_BOTH =
  ts.TypeFlags.StringLike |
  ts.TypeFlags.BooleanLike |
  ts.TypeFlags.BigIntLike |
  ts.TypeFlags.NumberLiteral |
  ts.TypeFlags.EnumLiteral |
  ts.TypeFlags.ESSymbolLike |
  ts.TypeFlags.Null |
  ts.TypeFlags.Never |
  ts.TypeFlags.Object |
  ts.TypeFlags.NonPrimitive;
const STRING_LIKE = ts.TypeFlags.StringLike;

type Services = ParserServicesWithTypeInformation;

function isTyped(services: GuardContext['sourceCode']['parserServices']): services is Services {
  return services?.program !== null && services?.program !== undefined;
}

function everyPart(checker: TypeScript.TypeChecker, type: TypeScript.Type, flags: number): boolean {
  return everyResolvedPart(checker, type, {
    split: (part) => (part.isUnionOrIntersection() ? part.types : undefined),
    accepts: (part) => (part.flags & flags) !== 0,
  });
}

type Search = {
  readonly receiver: TSESTree.Expression;
  readonly argument: TSESTree.CallExpressionArgument | undefined;
};

function searchOf(node: TSESTree.Node): Search | undefined {
  if (node.type !== AST_NODE_TYPES.BinaryExpression) {
    return undefined;
  }
  const { left } = node;
  return left.type === AST_NODE_TYPES.CallExpression &&
    left.callee.type === AST_NODE_TYPES.MemberExpression
    ? { receiver: left.callee.object, argument: left.arguments[0] }
    : undefined;
}

function keepsResult(services: Services, { receiver, argument }: Search): boolean {
  if (argument === undefined || argument.type === AST_NODE_TYPES.SpreadElement) {
    return false;
  }
  const checker = services.program.getTypeChecker();
  const searched = services.getTypeAtLocation(argument);
  const onString = !everyPart(checker, services.getTypeAtLocation(receiver), ~STRING_LIKE);
  return everyPart(checker, searched, onString ? STRING_LIKE : SAME_UNDER_BOTH);
}

function preferIncludesGuard(descriptor: Descriptor, context: GuardContext): Descriptor {
  const node = reportedNode(descriptor, 'preferIncludes');
  if (node === undefined) {
    return descriptor;
  }
  const services = context.sourceCode.parserServices;
  const search = searchOf(node);
  return isTyped(services) && search !== undefined && keepsResult(services, search)
    ? descriptor
    : demoted(descriptor);
}

export const PREFER_INCLUDES: FixGuard = { status: 'review', guard: preferIncludesGuard };
