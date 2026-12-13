import { readFileSync } from 'node:fs';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../typed/typescript-program.mts';
import {
  type Report,
  ancestorsOf,
  callTaking,
  dottedName,
  enclosingFunction,
  unwrapped,
} from '../report-nodes.mts';
import { importedFrom, moduleFile } from '../module-files.mts';

type Node = TypeScript.Node;

const ts = typescriptApi();

const TEST_NAMES = new Set(['it', 'test']);
const GROUP_NAMES = new Set(['describe', 'suite', 'context']);
const RUNNER_MODULES = new Set(['vitest', '@jest/globals', 'node:test', 'mocha', 'bun:test']);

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
    return isTestFunction(inner.whenTrue) && isTestFunction(inner.whenFalse);
  }
  return isTestFunction(inner) || isExtendedTest(sourceFile, inner);
}

function declaredIn(statements: readonly Node[], name: string): Node | undefined {
  for (const statement of statements) {
    if (!ts.isVariableStatement(statement)) {
      continue;
    }
    const found = statement.declarationList.declarations.find(
      (declaration) => ts.isIdentifier(declaration.name) && declaration.name.text === name,
    );
    if (found !== undefined) {
      return found;
    }
  }
  return undefined;
}

function binds(scope: Node, name: string): Node | 'parameter' | undefined {
  if (ts.isFunctionLike(scope)) {
    const shadows = scope.parameters.some(
      (parameter) => ts.isIdentifier(parameter.name) && parameter.name.text === name,
    );
    return shadows ? 'parameter' : undefined;
  }
  return ts.isBlock(scope) || ts.isSourceFile(scope) || ts.isModuleBlock(scope)
    ? declaredIn(scope.statements, name)
    : undefined;
}

function localAlias(sourceFile: TypeScript.SourceFile, call: Node, name: string): boolean {
  for (const scope of ancestorsOf(call)) {
    const bound = binds(scope, name);
    if (bound === 'parameter') {
      return false;
    }
    if (bound !== undefined && ts.isVariableDeclaration(bound)) {
      return bound.initializer !== undefined && isTestAlias(sourceFile, bound.initializer);
    }
  }
  return false;
}

const extendedExports = new Map<string, boolean>();

function exportsExtendedTest(file: string, name: string): boolean {
  const key = `${file}\0${name}`;
  const known = extendedExports.get(key);
  if (known !== undefined) {
    return known;
  }
  const escaped = name.replaceAll('$', '\\$');
  const pattern = new RegExp(`\\b${escaped}\\s*(?::[^=]*)?=\\s*[\\w$.]+\\.extend\\s*[<(]`, 'u');
  const found = pattern.test(readFileSync(file, 'utf8'));
  extendedExports.set(key, found);
  return found;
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
  return localAlias(report.sourceFile, call, callee.text) || isImportedTest(report, callee.text);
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
