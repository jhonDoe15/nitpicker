import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import {
  type Report,
  callTaking,
  dottedName,
  enclosingFunction,
  unwrapped,
} from './report-nodes.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const TEST_NAMES = new Set(['it', 'test']);
const GROUP_NAMES = new Set(['describe', 'suite', 'context']);
const RUNNER_MODULES = new Set(['vitest', '@jest/globals', 'node:test', 'mocha', 'bun:test']);
const MODULE_SUFFIXES = ['', '.ts', '.tsx', '.mts', '.cts', '.js', '.jsx', '.mjs', '.cjs'];
const INDEX_FILES = ['index.ts', 'index.tsx', 'index.js'];

function rootName(node: Node): string | undefined {
  return dottedName(node)?.split('.')[0];
}

function isTestFunction(node: Node): boolean {
  return TEST_NAMES.has(rootName(node) ?? '');
}

function isRunnerTest(sourceFile: TypeScript.SourceFile, node: Node): boolean {
  const name = rootName(node);
  const specifier = name === undefined ? undefined : importedFrom(sourceFile, name);
  return TEST_NAMES.has(name ?? '') || RUNNER_MODULES.has(specifier ?? '');
}

function isExtendedTest(sourceFile: TypeScript.SourceFile, node: Node): boolean {
  const inner = unwrapped(node);
  return (
    ts.isCallExpression(inner) &&
    ts.isPropertyAccessExpression(inner.expression) &&
    inner.expression.name.text === 'extend' &&
    isRunnerTest(sourceFile, inner.expression.expression)
  );
}

function isTestAlias(sourceFile: TypeScript.SourceFile, init: Node): boolean {
  const inner = unwrapped(init);
  if (ts.isConditionalExpression(inner)) {
    return isTestFunction(inner.whenTrue) || isTestFunction(inner.whenFalse);
  }
  if (ts.isBinaryExpression(inner)) {
    return isTestFunction(inner.left) || isTestFunction(inner.right);
  }
  return isTestFunction(inner) || isExtendedTest(sourceFile, inner);
}

function localAlias(sourceFile: TypeScript.SourceFile, name: string): boolean {
  let found = false;
  const visit = (node: Node): void => {
    if (
      ts.isVariableDeclaration(node) &&
      ts.isIdentifier(node.name) &&
      node.name.text === name &&
      node.initializer !== undefined
    ) {
      found ||= isTestAlias(sourceFile, node.initializer);
    }
    ts.forEachChild(node, visit);
  };
  visit(sourceFile);
  return found;
}

function importedFrom(sourceFile: TypeScript.SourceFile, name: string): string | undefined {
  for (const statement of sourceFile.statements) {
    if (!ts.isImportDeclaration(statement) || !ts.isStringLiteral(statement.moduleSpecifier)) {
      continue;
    }
    const bindings = statement.importClause?.namedBindings;
    const named =
      bindings !== undefined && ts.isNamedImports(bindings)
        ? bindings.elements.some((element) => element.name.text === name)
        : false;
    if (named || statement.importClause?.name?.text === name) {
      return statement.moduleSpecifier.text;
    }
  }
  return undefined;
}

function moduleFile(fromFile: string, specifier: string): string | undefined {
  const base = path.resolve(path.dirname(fromFile), specifier);
  const candidates = [
    ...MODULE_SUFFIXES.map((suffix) => `${base}${suffix}`),
    ...MODULE_SUFFIXES.slice(1).map((suffix) => `${base.replace(/\.[cm]?js$/u, '')}${suffix}`),
    ...INDEX_FILES.map((file) => path.join(base, file)),
  ];
  return candidates.find((candidate) => existsSync(candidate) && !candidate.endsWith(path.sep));
}

function exportsExtendedTest(file: string, name: string): boolean {
  const text = readFileSync(file, 'utf8');
  return new RegExp(`\\b${name}\\s*(?::[^=]*)?=\\s*[\\w$.]+\\.extend\\s*[<(]`, 'u').test(text);
}

function isImportedTest(report: Report, name: string): boolean {
  const specifier = importedFrom(report.sourceFile, name);
  if (specifier === undefined || RUNNER_MODULES.has(specifier)) {
    return false;
  }
  if (TEST_NAMES.has(name)) {
    return true;
  }
  if (!specifier.startsWith('.')) {
    return false;
  }
  const file = moduleFile(report.absolutePath, specifier);
  return file !== undefined && exportsExtendedTest(file, name);
}

function isAliasedTestCall(report: Report, call: TypeScript.CallExpression): boolean {
  const callee = unwrapped(call.expression);
  if (ts.isPropertyAccessExpression(callee)) {
    const parts = dottedName(callee)?.split('.') ?? [];
    return isTestFunction(callee) && !parts.some((part) => GROUP_NAMES.has(part));
  }
  if (!ts.isIdentifier(callee) || TEST_NAMES.has(callee.text)) {
    return false;
  }
  return localAlias(report.sourceFile, callee.text) || isImportedTest(report, callee.text);
}

export function isExpectInAliasedTest(report: Report): boolean {
  const callback = enclosingFunction(report.node);
  const call = callback === undefined ? undefined : callTaking(callback);
  if (call === undefined) {
    return false;
  }
  const callee = unwrapped(call.expression);
  if (ts.isIdentifier(callee) && TEST_NAMES.has(callee.text)) {
    return isImportedTest(report, callee.text);
  }
  return isAliasedTestCall(report, call);
}
