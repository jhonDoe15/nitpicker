import vm from 'node:vm';
import ts from 'typescript';
import { findFunction } from '../extract/module-bindings.mts';
import { depthFirst } from '../model/traversal.mts';
import type { EntryFunction, RequireModule } from '../model/contract-types.mts';
import { PLAIN_SCRIPT_FILE } from '../../../shared/patterns/file-patterns.mts';

type ExportsObject = Record<string, unknown>;
type ModuleFactory = (
  exports: ExportsObject,
  require: RequireModule,
  module: { exports: ExportsObject },
) => void;

function isAsyncLike(node: ts.Node): boolean {
  const asynchronous = (ts.canHaveModifiers(node) ? (ts.getModifiers(node) ?? []) : []).some(
    (item) => item.kind === ts.SyntaxKind.AsyncKeyword,
  );
  const generator = 'asteriskToken' in node && node.asteriskToken !== undefined;
  return ts.isFunctionLike(node) && (asynchronous || generator);
}

function childrenOf(node: ts.Node): readonly ts.Node[] {
  return node.getChildren();
}

function topLevelBindings(sourceFile: ts.SourceFile): Map<string, ts.Node> {
  const bindings = new Map<string, ts.Node>();
  for (const statement of sourceFile.statements) {
    if (
      (ts.isFunctionDeclaration(statement) || ts.isClassDeclaration(statement)) &&
      statement.name !== undefined
    ) {
      bindings.set(statement.name.text, statement);
    }
    if (ts.isVariableStatement(statement)) {
      for (const declaration of statement.declarationList.declarations) {
        if (ts.isIdentifier(declaration.name)) {
          bindings.set(declaration.name.text, declaration);
        }
      }
    }
  }
  return bindings;
}

function reachableFrom(entry: ts.Node, sourceFile: ts.SourceFile): ts.Node[] {
  const bindings = topLevelBindings(sourceFile);
  const reached = new Set<ts.Node>([entry]);
  for (const node of reached) {
    for (const child of depthFirst<ts.Node>(node, childrenOf)) {
      const target = ts.isIdentifier(child) ? bindings.get(child.text) : undefined;
      if (target !== undefined) {
        reached.add(target);
      }
    }
  }
  return [...reached];
}

function isModuleFactory(value: unknown): value is ModuleFactory {
  return typeof value === 'function';
}

function isEntryFunction(value: unknown): value is EntryFunction {
  return typeof value === 'function';
}

export function entryShape({ file, text, entry }: { file: string; text: string; entry: string }): {
  params: string[];
  async: boolean;
} {
  const sourceFile = ts.createSourceFile(file, text, ts.ScriptTarget.ES2022, true);
  const declaration = findFunction(sourceFile, entry);
  if (declaration === undefined) {
    throw new Error(`oracle: entry ${entry} is not a top-level function in ${file}`);
  }
  return {
    params: declaration.parameters.map((parameter) => parameter.name.getText(sourceFile)),
    async: reachableFrom(declaration, sourceFile).some((node) =>
      depthFirst<ts.Node>(node, childrenOf).some(isAsyncLike),
    ),
  };
}

export function compileEntry({
  file,
  text,
  entry,
}: {
  file: string;
  text: string;
  entry: string;
}): (requireModule: RequireModule) => EntryFunction {
  const output = ts.transpileModule(text, {
    fileName: file.replace(PLAIN_SCRIPT_FILE, '.ts'),
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const wrapped = `(function (exports, require, module) {\n${output}\nexports.__flowEntry = ${entry};\n})`;
  const script = new vm.Script(wrapped, { filename: file });
  const context = vm.createContext({});
  const factory: unknown = script.runInContext(context);
  if (!isModuleFactory(factory)) {
    throw new Error(`oracle: ${file} did not compile to a module function`);
  }
  return function load(requireModule) {
    const module: { exports: ExportsObject } = { exports: {} };
    factory(module.exports, requireModule, module);
    const loaded = module.exports['__flowEntry'];
    if (!isEntryFunction(loaded)) {
      throw new Error(`oracle: ${entry} in ${file} is not a function`);
    }
    return loaded;
  };
}
