import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import {
  type RunnerApis,
  kindOfObject,
  propertyName,
} from '../../rules/runner-apis/runner-apis.mts';
import { memberRoot, type SourceCode } from '../../rules/typed/node-views.mts';
import { contains, variableNamed } from '../../rules/analysis/ancestry/ancestry.mts';

const WORKER_CALLS = new Map([
  ['useFakeTimers', 'fake timers'],
  ['setSystemTime', 'the fake clock'],
  ['spyOn', 'a spy'],
  ['stubGlobal', 'a stubbed global'],
  ['stubEnv', 'a stubbed environment variable'],
]);
const RUNNER_KINDS = new Set(['vitest', 'jest']);
const MOCK_SETTERS = new Set([
  'mockImplementation',
  'mockImplementationOnce',
  'mockReturnValue',
  'mockReturnValueOnce',
  'mockResolvedValue',
  'mockResolvedValueOnce',
  'mockRejectedValue',
  'mockRejectedValueOnce',
]);

function isProcessMember(sourceCode: SourceCode, node: TSESTree.Node, name: string): boolean {
  return (
    node.type === AST_NODE_TYPES.MemberExpression &&
    node.object.type === AST_NODE_TYPES.Identifier &&
    node.object.name === 'process' &&
    (variableNamed(sourceCode, node.object)?.defs.length ?? 0) === 0 &&
    propertyName(node) === name
  );
}

export function envWrite(sourceCode: SourceCode, target: TSESTree.Node): boolean {
  return (
    target.type === AST_NODE_TYPES.MemberExpression &&
    (isProcessMember(sourceCode, target.object, 'env') ||
      isProcessMember(sourceCode, target, 'env'))
  );
}

function declaredOutside(
  sourceCode: SourceCode,
  identifier: TSESTree.Identifier,
  owner: TSESTree.Node,
): boolean {
  const definition = variableNamed(sourceCode, identifier)?.defs[0];
  return definition !== undefined && !contains(owner, definition.name);
}

function sharedMockSetter(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  owner: TSESTree.Node,
): boolean {
  const { callee } = call;
  return (
    callee.type === AST_NODE_TYPES.MemberExpression &&
    MOCK_SETTERS.has(propertyName(callee) ?? '') &&
    callee.object.type === AST_NODE_TYPES.Identifier &&
    declaredOutside(sourceCode, callee.object, owner)
  );
}

function spiesOnLocalObject(
  sourceCode: SourceCode,
  call: TSESTree.CallExpression,
  owner: TSESTree.Node,
): boolean {
  const target = call.arguments[0];
  const root = target === undefined ? undefined : memberRoot(target);
  if (root?.type !== AST_NODE_TYPES.Identifier) {
    return true;
  }
  const definition = variableNamed(sourceCode, root)?.defs[0];
  return definition !== undefined && contains(owner, definition.name);
}

type TestCall = { readonly call: TSESTree.CallExpression; readonly owner: TSESTree.Node };

function runnerMethodState(
  sourceCode: SourceCode,
  { call, owner }: TestCall,
  method: string | undefined,
): string | undefined {
  if (method === undefined || (method === 'spyOn' && spiesOnLocalObject(sourceCode, call, owner))) {
    return undefined;
  }
  return WORKER_CALLS.get(method);
}

export function workerStateCall(
  apis: RunnerApis,
  sourceCode: SourceCode,
  testCall: TestCall,
): string | undefined {
  const { call, owner } = testCall;
  const { callee } = call;
  if (callee.type !== AST_NODE_TYPES.MemberExpression) {
    return undefined;
  }
  if (RUNNER_KINDS.has(kindOfObject(apis, callee.object) ?? '')) {
    const state = runnerMethodState(sourceCode, testCall, propertyName(callee));
    if (state !== undefined) {
      return state;
    }
  }
  if (isProcessMember(sourceCode, callee, 'chdir')) {
    return 'the working directory change';
  }
  return sharedMockSetter(sourceCode, call, owner)
    ? 'the implementation set on a mock declared outside the test'
    : undefined;
}
