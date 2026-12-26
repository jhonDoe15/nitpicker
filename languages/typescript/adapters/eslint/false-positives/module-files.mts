import { existsSync, statSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../typed/typescript-program.mts';
import { JAVASCRIPT_FILE } from '../../../../../shared/patterns/file-patterns.mts';

const ts = typescriptApi();

const MODULE_SUFFIXES = ['', '.ts', '.tsx', '.mts', '.cts', '.d.ts', '.js', '.jsx', '.mjs', '.cjs'];
const INDEX_FILES = ['index.ts', 'index.tsx', 'index.js'];

function isFile(candidate: string): boolean {
  return existsSync(candidate) && statSync(candidate).isFile();
}

export function moduleFile(fromFile: string, specifier: string): string | undefined {
  if (!specifier.startsWith('.')) {
    return undefined;
  }
  const base = path.resolve(path.dirname(fromFile), specifier);
  const stem = base.replace(JAVASCRIPT_FILE, '');
  const candidates = [
    ...MODULE_SUFFIXES.map((suffix) => `${base}${suffix}`),
    ...MODULE_SUFFIXES.slice(1).map((suffix) => `${stem}${suffix}`),
    ...INDEX_FILES.map((file) => path.join(base, file)),
  ];
  return candidates.find(isFile);
}

function bindsName(clause: TypeScript.ImportClause | undefined, name: string): boolean {
  const bindings = clause?.namedBindings;
  const named =
    bindings !== undefined &&
    ts.isNamedImports(bindings) &&
    bindings.elements.some((element) => element.name.text === name);
  return named || clause?.name?.text === name;
}

export function importedFrom(sourceFile: TypeScript.SourceFile, name: string): string | undefined {
  for (const statement of sourceFile.statements) {
    if (
      ts.isImportDeclaration(statement) &&
      ts.isStringLiteral(statement.moduleSpecifier) &&
      bindsName(statement.importClause, name)
    ) {
      return statement.moduleSpecifier.text;
    }
  }
  return undefined;
}
