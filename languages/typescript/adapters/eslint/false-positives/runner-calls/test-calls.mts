import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import {
  type Report,
  ancestorsOf,
  callTaking,
  calleeName,
  commentTexts,
  enclosingCall,
  isFunctionNode,
  unwrapped,
} from '../report-nodes.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const DESCRIBE_ARGUMENTS_WITH_OPTIONS = 3;
const INSPECTING_CALLS = new Set(['expect', 'expect.soft', 'vi.mocked', 'jest.mocked', 'mocked']);

function isMemberRead(node: Node): boolean {
  const inner = unwrapped(node);
  return ts.isPropertyAccessExpression(inner) || ts.isElementAccessExpression(inner);
}

function argumentHolding(node: Node): Node | undefined {
  const chain = [node, ...ancestorsOf(node)];
  return chain.find((candidate) => {
    const call = callTaking(candidate);
    return call?.arguments[0] === candidate && isMemberRead(candidate);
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
    .every((step) => !(ts.isCallExpression(step) || ts.isFunctionLike(step)));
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

const EXPECTED_ERROR = /^\/[/*]+\s*@ts-expect-error\b/u;

function testCallbackOf(call: TypeScript.CallExpression): Node | undefined {
  return [...call.arguments].reverse().find(isFunctionNode);
}

export function assertsByExpectedError(report: Report): boolean {
  const call = enclosingCall(report.node);
  const callback = call === undefined ? undefined : testCallbackOf(call);
  return (
    callback !== undefined &&
    commentTexts(report.sourceFile, callback).some((comment) => EXPECTED_ERROR.test(comment))
  );
}

function isOptionsArgument(node: Node | undefined): boolean {
  const inner = node === undefined ? undefined : unwrapped(node);
  return (
    inner !== undefined &&
    (ts.isObjectLiteralExpression(inner) ||
      ts.isIdentifier(inner) ||
      ts.isPropertyAccessExpression(inner))
  );
}

export function isDescribeWithOptions(report: Report): boolean {
  const call = [report.node, ...ancestorsOf(report.node)].find(
    (candidate): candidate is TypeScript.CallExpression =>
      ts.isCallExpression(candidate) &&
      candidate.arguments[0]?.getStart(report.sourceFile) === report.position,
  );
  if (call === undefined || call.arguments.length < DESCRIBE_ARGUMENTS_WITH_OPTIONS) {
    return false;
  }
  const last = call.arguments.at(-1);
  return isOptionsArgument(call.arguments[1]) && last !== undefined && isFunctionNode(last);
}
