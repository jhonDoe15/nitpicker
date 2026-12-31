import { readFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import { isFile } from '../../../../../shared/filesystem.mts';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { appendAll, lastOf } from '../../../../../shared/lists/lists.mts';
import { scriptKindOf } from '../../modules/module-sources.mts';

const TEST_NAMES = ['describe', 'suite', 'context', 'it', 'test', 'specify', 'xit', 'fit', 'xtest'];
const NAMES: ReadonlySet<string> = new Set(TEST_NAMES);
const CALL_TEXT = new RegExp(`^\\s*(?:${TEST_NAMES.join('|')})\\s*[.(\`<[?!/]`, 'mu');

/** Whether a statement at the top of the file calls a test function; only such a file needs a runner to collect it. */
export function startsTestCall(file: string): boolean {
  const text = isFile(file) ? readFileSync(file, 'utf8') : '';
  return CALL_TEXT.test(text) && hasTopLevelCall(file, text);
}

function hasTopLevelCall(file: string, text: string): boolean {
  const ts = lazyTypeScriptApi();
  const { statements } = ts.createSourceFile(
    file,
    text,
    ts.ScriptTarget.Latest,
    false,
    scriptKindOf(file),
  );
  return statements.some(
    (statement) => ts.isExpressionStatement(statement) && isTestCall(ts, statement.expression),
  );
}

function calleeOf(ts: typeof TypeScript, node: TypeScript.Expression): TypeScript.Expression[] {
  if (ts.isTaggedTemplateExpression(node)) {
    return [node.tag];
  }
  return ts.isCallExpression(node) ||
    ts.isPropertyAccessExpression(node) ||
    ts.isElementAccessExpression(node) ||
    ts.isNonNullExpression(node)
    ? [node.expression]
    : [];
}

function isTestCall(ts: typeof TypeScript, expression: TypeScript.Expression): boolean {
  const chain = [expression];
  for (const link of chain) {
    appendAll(chain, calleeOf(ts, link));
  }
  const root = lastOf(chain, expression);
  return ts.isCallExpression(expression) && ts.isIdentifier(root) && NAMES.has(root.text);
}
