import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import ts from 'typescript';
import { afterAll, describe, expect, it } from 'vitest';
import { importClosure as untypedImportClosure } from '../../../../../shared/import-closure.mts';
import { checkoutModulePath } from '../../../../../shared/paths/checkout-module.mts';
import { PLUGIN_RULE_FILES } from '../plugin-rules/plugin-rule-files.mts';

const importClosure: (files: readonly string[], root: string) => Map<string, string> =
  untypedImportClosure;

const packageRoot = path.resolve(import.meta.dirname, '../../../../..');

function specifierOf(node: ts.Node): ts.Node | undefined {
  if (ts.isImportDeclaration(node)) {
    return node.importClause?.phaseModifier === ts.SyntaxKind.TypeKeyword
      ? undefined
      : node.moduleSpecifier;
  }
  if (ts.isExportDeclaration(node)) {
    return node.isTypeOnly ? undefined : node.moduleSpecifier;
  }
  const loads =
    ts.isCallExpression(node) &&
    (node.expression.kind === ts.SyntaxKind.ImportKeyword ||
      node.expression.getText().endsWith('require') ||
      node.expression.getText().startsWith('createRequire('));
  return loads ? node.arguments[0] : undefined;
}

function loadedBy(file: string, root: string): string[] {
  const text = readFileSync(checkoutModulePath(path.join(root, file)), 'utf8');
  const loaded: string[] = [];
  const visit = (node: ts.Node): void => {
    const specifier = specifierOf(node);
    if (
      specifier !== undefined &&
      ts.isStringLiteralLike(specifier) &&
      specifier.text.startsWith('.')
    ) {
      loaded.push(path.posix.join(path.posix.dirname(file), specifier.text));
    }
    ts.forEachChild(node, visit);
  };
  visit(ts.createSourceFile('module.ts', text, ts.ScriptTarget.Latest, true));
  return loaded;
}

function compiled(file: string): string {
  return file.replace(/\.mts$/u, '.mjs');
}

function unhashed(entry: string, listed: readonly string[], root: string): string[] {
  const hashed = new Set([...importClosure(listed, root).keys()].map(compiled));
  const reached = new Set([entry]);
  for (const file of reached) {
    if (/\.[cm]?[jt]s$/u.test(file)) {
      for (const loaded of loadedBy(file, root)) reached.add(loaded);
    }
  }
  return [...reached]
    .map(compiled)
    .filter((file) => !hashed.has(file))
    .sort();
}

const made = mkdtempSync(path.join(tmpdir(), 'nitpicker-plugin-files-'));
afterAll(() => {
  rmSync(made, { recursive: true, force: true });
});

describe('the plugin files a stored result depends on', () => {
  it('cover every module the plugin loads', () => {
    const entry = 'languages/typescript/preset/eslint-plugin/index.mjs';

    expect(unhashed(entry, PLUGIN_RULE_FILES, packageRoot)).toEqual([]);
  });

  it('are all still there', () => {
    const gone = PLUGIN_RULE_FILES.filter(
      (file) => !existsSync(checkoutModulePath(path.join(packageRoot, file))),
    );

    expect(gone).toEqual([]);
  });

  it('name a helper that no listed file leads to', () => {
    const files = {
      'index.mjs': "export const rules = () => import('./rule.mjs');",
      'rule.mjs': [
        "import { createRequire } from 'node:module';",
        "import './imported.mjs';",
        "createRequire(import.meta.url)('./required.cjs');",
      ].join('\n'),
      'imported.mjs': '',
      'required.cjs': '',
    };
    for (const [name, text] of Object.entries(files)) writeFileSync(path.join(made, name), text);

    expect(unhashed('index.mjs', ['index.mjs'], made)).toEqual(['required.cjs']);
    expect(unhashed('index.mjs', ['index.mjs', 'required.cjs'], made)).toEqual([]);
  });
});
