import { readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { ts } from '../../../../typescript-api/typescript-api.mts';
import { scriptKindOf } from '../../../modules/module-sources.mts';
import {
  frameworkReachedThroughShared,
  UI_FRAMEWORK,
} from '../../rules/syntax/no-ui-framework-in-domain.mts';

function withoutParentheses(node: TypeScript.Node): TypeScript.Node {
  const pending = [node];
  for (const current of pending) {
    if (ts.isParenthesizedExpression(current)) {
      pending.push(current.expression);
    }
  }
  return pending.at(-1) ?? node;
}

function textOf(node: TypeScript.Node | undefined): string | undefined {
  const plain = node === undefined ? undefined : withoutParentheses(node);
  return plain !== undefined && ts.isStringLiteralLike(plain) ? plain.text : undefined;
}

function isLoad(node: TypeScript.CallExpression): boolean {
  const callee = withoutParentheses(node.expression);
  return (
    callee.kind === ts.SyntaxKind.ImportKeyword ||
    (ts.isIdentifier(callee) && callee.text === 'require')
  );
}

function sourceOf(node: TypeScript.Node): string | undefined {
  if (ts.isImportDeclaration(node) || ts.isExportDeclaration(node)) {
    return textOf(node.moduleSpecifier);
  }
  if (ts.isImportEqualsDeclaration(node) && ts.isExternalModuleReference(node.moduleReference)) {
    return textOf(node.moduleReference.expression);
  }
  return ts.isCallExpression(node) && isLoad(node) ? textOf(node.arguments[0]) : undefined;
}

function moduleSources(file: string): Set<string> {
  const text = readFileSync(file, 'utf8');
  const tree = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true, scriptKindOf(file));
  const sources = new Set<string>();
  function visit(node: TypeScript.Node): void {
    const source = sourceOf(node);
    if (source !== undefined) {
      sources.add(source);
    }
    ts.forEachChild(node, visit);
  }
  visit(tree);
  return sources;
}

function reachedFrameworks(filename: string): Record<string, string> {
  if (!path.isAbsolute(filename)) {
    return {};
  }
  const sources = [...moduleSources(filename)].filter((source) => !UI_FRAMEWORK.test(source));
  return Object.fromEntries(
    sources.flatMap((source) => {
      const framework = frameworkReachedThroughShared(source, filename);
      return framework === undefined ? [] : [[source, framework]];
    }),
  );
}

/** The UI framework pattern, and the framework each module source of the file reaches through shared/. */
export function uiFrameworkFacts(filename: string): Record<string, string> {
  return {
    frameworks: UI_FRAMEWORK.source,
    'through-shared': JSON.stringify(reachedFrameworks(filename)),
  };
}
