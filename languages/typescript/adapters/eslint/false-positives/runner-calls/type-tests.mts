import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import { commentAt } from '../../syntax.mts';
import { type Report, dottedName } from '../report-nodes.mts';
import { TYPE_TEST_FILE } from '../../../../../../shared/patterns/file-patterns.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const RUNTIME_TEST_CALLS = new Set(['it', 'test', 'describe', 'suite', 'context', 'bench']);
const EXPECTED_ERROR = /^\/*\s*@ts-expect-error(?<description>.*)/su;
const MINIMUM_DESCRIPTION_LENGTH = 3;

function isRuntimeTestCall(node: Node): boolean {
  if (!ts.isCallExpression(node)) {
    return false;
  }
  const root = dottedName(node.expression)?.split('.')[0];
  return RUNTIME_TEST_CALLS.has(root ?? '');
}

function hasRuntimeTestCall(sourceFile: TypeScript.SourceFile): boolean {
  const pending: Node[] = [sourceFile];
  for (const node of pending) {
    if (isRuntimeTestCall(node)) {
      return true;
    }
    ts.forEachChild(node, (child) => {
      pending.push(child);
    });
  }
  return false;
}

function describedExpectedError(comment: string): boolean {
  const body = comment.startsWith('/*') ? comment.slice(2, comment.length - 2) : comment.slice(2);
  const description = EXPECTED_ERROR.exec(body.trimStart())?.groups?.['description'];
  return (
    description !== undefined && Array.from(description.trim()).length >= MINIMUM_DESCRIPTION_LENGTH
  );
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
