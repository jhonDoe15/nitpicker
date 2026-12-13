import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { commentAt } from '../../syntax.mts';
import { type Report, dottedName } from '../report-nodes.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const TYPE_TEST_FILE = /\.(?:test|spec)-d\.[cm]?[jt]sx?$/u;
const RUNTIME_TEST_CALLS = new Set(['it', 'test', 'describe', 'suite', 'context', 'bench']);
const EXPECTED_ERROR = /^\/*\s*@ts-expect-error(?<description>.*)/su;
const MINIMUM_DESCRIPTION_LENGTH = 3;

const runtimeTestFiles = new WeakMap<TypeScript.SourceFile, boolean>();

function hasRuntimeTestCall(sourceFile: TypeScript.SourceFile): boolean {
  const known = runtimeTestFiles.get(sourceFile);
  if (known !== undefined) {
    return known;
  }
  let found = false;
  const visit = (node: Node): void => {
    if (found) {
      return;
    }
    if (ts.isCallExpression(node)) {
      const root = dottedName(node.expression)?.split('.')[0];
      found = RUNTIME_TEST_CALLS.has(root ?? '');
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile);
  runtimeTestFiles.set(sourceFile, found);
  return found;
}

function describedExpectedError(comment: string): boolean {
  const body = comment.startsWith('/*') ? comment.slice(2, -2) : comment.slice(2);
  const description = EXPECTED_ERROR.exec(body.trimStart())?.groups?.['description'];
  return description !== undefined && [...description.trim()].length >= MINIMUM_DESCRIPTION_LENGTH;
}

export function isDescribedTypeTestDirective(report: Report, isTestFile: () => boolean): boolean {
  const comment = commentAt(report.sourceFile.text, report.position, undefined);
  if (comment === undefined || !describedExpectedError(comment)) {
    return false;
  }
  return (
    TYPE_TEST_FILE.test(report.relativePath) ||
    (isTestFile() && !hasRuntimeTestCall(report.sourceFile))
  );
}
