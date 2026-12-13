import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { ancestorsOf, callTaking, calleeName, isFunctionNode, unwrapped } from './report-nodes.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const INSPECTING_CALLS = new Set(['expect', 'expect.soft', 'vi.mocked', 'jest.mocked', 'mocked']);

function isMemberRead(node: Node): boolean {
  const inner = unwrapped(node);
  return ts.isPropertyAccessExpression(inner) || ts.isElementAccessExpression(inner);
}

function argumentHolding(node: Node): Node | undefined {
  const chain = [node, ...ancestorsOf(node)];
  return chain.find((candidate) => {
    const call = callTaking(candidate);
    return call !== undefined && isMemberRead(candidate);
  });
}

export function isInspectedMethod(node: Node): boolean {
  const argument = argumentHolding(node);
  if (argument === undefined) {
    return false;
  }
  const between = [node, ...ancestorsOf(node)];
  const reachesArgument = between
    .slice(0, between.indexOf(argument))
    .every((step) => !ts.isCallExpression(step) && !ts.isFunctionLike(step));
  const call = callTaking(argument);
  return reachesArgument && call !== undefined && INSPECTING_CALLS.has(calleeName(call) ?? '');
}

const MODULE_FACTORIES = new Map([
  ['jest.mock', 1],
  ['jest.doMock', 1],
  ['jest.unstable_mockModule', 1],
  ['vi.mock', 1],
  ['vi.doMock', 1],
  ['jest.isolateModules', 0],
  ['jest.isolateModulesAsync', 0],
]);

function isModuleFactory(node: Node): boolean {
  if (!isFunctionNode(node)) {
    return false;
  }
  const call = callTaking(node);
  const first = MODULE_FACTORIES.get(call === undefined ? '' : (calleeName(call) ?? ''));
  return (
    call !== undefined &&
    first !== undefined &&
    call.arguments.findIndex((argument) => argument === node) >= first
  );
}

export function isRequireInModuleFactory(node: Node): boolean {
  return ancestorsOf(node).some(isModuleFactory);
}
