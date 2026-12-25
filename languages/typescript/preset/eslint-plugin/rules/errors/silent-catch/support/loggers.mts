import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { lastName, memberName, namesLog, unwrap } from './names.mts';
import { variableOf } from './scope.mts';
import type { SourceCode } from '../../../typed/node-views.mts';

const { DefinitionType } = TSESLint.Scope;

const DEBUG = 'debug';
const LOG_METHODS: ReadonlySet<string> = new Set([
  'trace',
  DEBUG,
  'info',
  'warn',
  'error',
  'fatal',
  'log',
]);

function writesStderr(callee: TSESTree.MemberExpression): boolean {
  const object = unwrap(callee.object);
  return (
    memberName(callee) === 'write' &&
    object.type === AST_NODE_TYPES.MemberExpression &&
    lastName(object.object) === 'process'
  );
}

function loggerCall(callee: TSESTree.MemberExpression): boolean {
  const receiver = lastName(callee.object);
  if (receiver === 'console') {
    return true;
  }
  if (receiver === 'stderr') {
    return writesStderr(callee);
  }
  const level = callee.computed || LOG_METHODS.has(memberName(callee) ?? '');
  return level && receiver !== undefined && (receiver === DEBUG || namesLog(receiver));
}

function importsDebug(sourceCode: SourceCode, maker: TSESTree.Node): boolean {
  if (maker.type === AST_NODE_TYPES.CallExpression) {
    return (
      lastName(maker.callee) === 'require' &&
      maker.arguments.some((arg) => arg.type === AST_NODE_TYPES.Literal && arg.value === DEBUG)
    );
  }
  return (variableOf(sourceCode, maker)?.defs ?? []).some(
    (def) =>
      def.type === DefinitionType.ImportBinding &&
      def.parent.type === AST_NODE_TYPES.ImportDeclaration &&
      def.parent.source.value === DEBUG,
  );
}

function isDebugFunction(sourceCode: SourceCode, callee: TSESTree.Node): boolean {
  return (variableOf(sourceCode, callee)?.defs ?? []).some((def) => {
    if (def.type !== DefinitionType.Variable || def.node.init === null) {
      return false;
    }
    const init = unwrap(def.node.init);
    return (
      init.type === AST_NODE_TYPES.CallExpression && importsDebug(sourceCode, unwrap(init.callee))
    );
  });
}

export function isLogger(sourceCode: SourceCode, call: TSESTree.CallExpression): boolean {
  const callee = unwrap(call.callee);
  return (
    (callee.type === AST_NODE_TYPES.MemberExpression && loggerCall(callee)) ||
    isDebugFunction(sourceCode, callee)
  );
}
