import { readFileSync } from 'node:fs';
import path from 'node:path';
import type TypeScript from 'typescript';
import { lazyTypeScriptApi } from '../../../typescript-api/lazy-typescript-api.mts';
import { fieldsOf, listOf, parseJson } from '../../../../../shared/values/readers.mts';
import { configFileNames, parsedTsconfig } from '../../modules/tsconfig-files.mts';
import { nearestAncestorTsconfig } from './ancestor-tsconfig.mts';

const JSX_NAMES: ReadonlyMap<number, string> = new Map([
  [1, 'preserve'],
  [2, 'react'],
  [3, 'react-native'],
  [4, 'react-jsx'],
  [5, 'react-jsxdev'],
]);

const LIB_FILE = /^lib\.(.+)\.d\.ts$/u;

const DECLARATION_FILE = /\.d\.[cm]?ts$/u;

const AMBIENT_BLOCK = /^declare\s+(?:global\b|module\s+['"])/mu;

const MODULE_WORD = /\b(?:import|export)\b/u;

function ancestorOptions(file: string): Record<string, unknown> {
  const { options } = parsedTsconfig(file);
  const jsx = options.jsx === undefined ? undefined : JSX_NAMES.get(options.jsx);
  const lib = options.lib?.map((name) => path.basename(name).replace(LIB_FILE, '$1'));
  return {
    ...(jsx === undefined ? {} : { jsx }),
    ...(options.jsxImportSource === undefined ? {} : { jsxImportSource: options.jsxImportSource }),
    ...(lib === undefined ? {} : { lib }),
  };
}

export function withAncestorSourceOptions(text: string, projectDirectory: string): string {
  const ancestor = nearestAncestorTsconfig(projectDirectory);
  if (ancestor === undefined) {
    return text;
  }
  const options = ancestorOptions(ancestor);
  if (Object.keys(options).length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const compilerOptions = { ...fieldsOf(config['compilerOptions']), ...options };
  return `${JSON.stringify({ ...config, compilerOptions }, null, 2)}\n`;
}

function isAmbientStatement(ts: typeof TypeScript, statement: TypeScript.Statement): boolean {
  if (ts.isNamespaceExportDeclaration(statement)) {
    return true;
  }
  return (
    ts.isModuleDeclaration(statement) &&
    (ts.isStringLiteral(statement.name) ||
      (statement.flags & ts.NodeFlags.GlobalAugmentation) !== 0)
  );
}

function isAmbientDeclaration(file: string, text: string): boolean {
  if (!MODULE_WORD.test(text)) {
    return true;
  }
  const ts = lazyTypeScriptApi();
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, false);
  return (
    !ts.isExternalModule(source) ||
    source.statements.some((statement) => isAmbientStatement(ts, statement))
  );
}

function isAmbient(file: string): boolean {
  const text = readFileSync(file, 'utf8');
  return DECLARATION_FILE.test(file) ? isAmbientDeclaration(file, text) : AMBIENT_BLOCK.test(text);
}

export function ancestorAmbientFiles(projectDirectory: string, ancestor: string): string[] {
  const directory = path.resolve(projectDirectory);
  return configFileNames(path.resolve(directory, ancestor))
    .map((file) => path.relative(directory, file))
    .filter((relative) => relative.startsWith(`..${path.sep}`))
    .filter((relative) => isAmbient(path.join(directory, relative)))
    .map((relative) => relative.split(path.sep).join('/'))
    .toSorted();
}

export function nearestAncestorAmbientFiles(projectDirectory: string): string[] {
  const ancestor = nearestAncestorTsconfig(projectDirectory);
  return ancestor === undefined ? [] : ancestorAmbientFiles(projectDirectory, ancestor);
}

export function withRootFiles(text: string, files: readonly string[]): string {
  if (files.length === 0) {
    return text;
  }
  const config = fieldsOf(parseJson(text));
  const listed = Array.isArray(config['files']) ? listOf(config['files']) : [];
  return `${JSON.stringify({ ...config, files: [...listed, ...files] }, null, 2)}\n`;
}
