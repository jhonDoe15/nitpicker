import { readFileSync, statSync } from 'node:fs';
import path from 'node:path';
import {
  AST_NODE_TYPES as AST,
  ASTUtils,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { isFunctionNode, type Bindings } from './syntax.mts';

const PLAIN: ReadonlySet<string> = new Set([
  'compression',
  'cookie-parser',
  'cors',
  'express-rate-limit',
  'express-session',
  'helmet',
  'morgan',
  'passport',
]);
const READS = /\breq(?:uest)?\s*\.\s*body\b|\{[^{}]*\bbody\b[^{}]*\}\s*=\s*req(?:uest)?\b/u;
const PARSES =
  /\b(?:express|bodyParser)\s*\.\s*(?:json|urlencoded|raw|text)\s*\(|(?:^|[^.\w])(?:json|urlencoded)\s*\(|body-?[pP]arser|[fF]ile-?[uU]pload|multipart|multer|busboy|formidable|multiparty|raw-body|\.on\(\s*['"]data['"]|\.pipe\(/u;
const STREAMED =
  /raw-body|getRawBody|co-body|busboy|formidable|multiparty|for\s+await\s*\([^)]*\breq\b|\breq(?:uest)?\s*\.\s*on\(\s*['"]data|\breq(?:uest)?\s*\.\s*body\s*=[^=]/u;
const QUOTED = /\/\/[^\n]*|\/\*[\s\S]*?\*\/|'[^'\n]*'|"[^"\n]*"/gu;
const SERVER_ERROR = /\b500\b|INTERNAL_SERVER_ERROR/u;
const SELECTS =
  /SyntaxError|entity\.|\binstanceof\b|\.(?:type|name|code)\s*[!=]==|EBADCSRFTOKEN|\b40\d\b|JSON\b|[pP]ars(?:e|ing)\b/u;
const MOUNTS = /\bRouter\s*\(|\.(?:get|post|put|patch|delete|route)\s*\(\s*['"/`]/u;
const RAISES =
  /\bthrow\b|\bnext\s*\(\s*[^)\s]|\bcallback\s*\(\s*new\b|\bpassport\b|\bcors\s*\(\s*\{/u;
const CATCHES = /\(\s*_?e(?:rr|rror)?\b[^()]*,[^(),]*,[^(),]*,[^(),]*\)|[eE]rror[hH]andler/u;
const FAILS = /\b(?:next|throw|async|await)\b/u;
const RELATIVE = /(?:\bfrom|\brequire\s*\(|\bimport\s*\()\s*['"](\.[^'"]*)['"]/gu;
const ENDINGS = [
  '',
  '.ts',
  '.tsx',
  '.mts',
  '.cts',
  '.js',
  '.jsx',
  '.mjs',
  '.cjs',
  '/index.ts',
  '/index.js',
];

function isFile(file: string): boolean {
  return statSync(file, { throwIfNoEntry: false })?.isFile() === true;
}

function moduleFile(specifier: string, from: string): string | undefined {
  const target = path.resolve(path.dirname(from), specifier);
  const written = target.replace(/\.([mc]?)js(x?)$/u, '.$1ts$2');
  return [written, ...ENDINGS.map((ending) => `${target}${ending}`)].find(isFile);
}

function moduleText(specifier: string, from: string, depth: number): string | undefined {
  const file = specifier.startsWith('.') ? moduleFile(specifier, from) : undefined;
  if (file === undefined) {
    return undefined;
  }
  const text = readFileSync(file, 'utf8');
  const code = text.split('\n').filter((line) => !line.trimStart().startsWith('//'));
  const imported =
    depth > 0
      ? [...text.matchAll(RELATIVE)].map(
          (found) => moduleText(found[1] ?? '', file, depth - 1) ?? '',
        )
      : [];
  return [...code, ...imported].join('\n');
}

export type Sources = {
  source: TSESLint.SourceCode;
  filename: string;
  bindings: Bindings;
};

function declared(sources: Sources, identifier: TSESTree.Identifier): TSESTree.Node | undefined {
  const scope = sources.source.getScope(identifier);
  const definition = ASTUtils.findVariable(scope, identifier)?.defs[0]?.node;
  if (definition?.type === AST.VariableDeclarator) {
    return definition.init ?? undefined;
  }
  return definition?.type === AST.FunctionDeclaration ? definition : undefined;
}

export function parameters(sources: Sources, argument: TSESTree.Node): string[] {
  const written = argument.type === AST.Identifier ? declared(sources, argument) : argument;
  if (written === undefined || !isFunctionNode(written)) {
    return [];
  }
  return written.params.map((parameter) =>
    parameter.type === AST.Identifier ? parameter.name : '',
  );
}

function rootOf(argument: TSESTree.Node): TSESTree.Node {
  let root = argument;
  while (root.type === AST.CallExpression || root.type === AST.MemberExpression) {
    root = root.type === AST.CallExpression ? root.callee : root.object;
  }
  return root;
}

function inlineText(sources: Sources, argument: TSESTree.Node): string | undefined {
  let text = sources.source.getText(argument);
  for (const [name, module] of sources.bindings) {
    if (module.startsWith('.') && text.includes(name)) {
      const imported = moduleText(module, sources.filename, 1);
      if (imported === undefined) {
        return undefined;
      }
      text += imported;
    }
  }
  return text;
}

function packageText(
  sources: Sources,
  argument: TSESTree.Node,
  module: string,
): string | undefined {
  const text = sources.source.getText(argument);
  if (module === 'express' && text.includes('.static(')) {
    return '';
  }
  if (module === 'express' || module === 'body-parser') {
    return text;
  }
  return PLAIN.has(module) ? '' : moduleText(module, sources.filename, 2);
}

function joined(sources: Sources, elements: readonly (TSESTree.Node | null)[]): string | undefined {
  const texts = elements.map((element) => (element === null ? '' : textOf(sources, element)));
  return texts.some((text) => text === undefined) ? undefined : texts.join('');
}

function textOf(sources: Sources, argument: TSESTree.Node): string | undefined {
  if (argument.type === AST.SpreadElement) {
    return undefined;
  }
  if (argument.type === AST.ArrayExpression) {
    return joined(sources, argument.elements);
  }
  const root = rootOf(argument);
  if (
    root.type === AST.Identifier &&
    root.name === 'require' &&
    argument.type === AST.CallExpression
  ) {
    const [given] = argument.arguments;
    return given?.type === AST.Literal
      ? moduleText(String(given.value), sources.filename, 2)
      : undefined;
  }
  if (isFunctionNode(argument)) {
    return inlineText(sources, argument);
  }
  if (root.type !== AST.Identifier) {
    return sources.source.getText(argument);
  }
  const module = sources.bindings.get(root.name);
  if (module !== undefined) {
    return packageText(sources, argument, module);
  }
  const value = declared(sources, root);
  return value === undefined
    ? undefined
    : sources.source.getText(argument) + sources.source.getText(value);
}

export function cannotParse(sources: Sources, argument: TSESTree.Node): boolean {
  const text = textOf(sources, argument);
  return text !== undefined && !PARSES.test(text);
}

export function cannotCatch(sources: Sources, argument: TSESTree.Node): boolean {
  const text = textOf(sources, argument);
  return text !== undefined && !CATCHES.test(text);
}

export function cannotFail(sources: Sources, handlers: readonly TSESTree.Node[]): boolean {
  return handlers.every(
    (handler) => isFunctionNode(handler) && !FAILS.test(sources.source.getText(handler)),
  );
}

export function passesNoError(sources: Sources, argument: TSESTree.Node): boolean {
  const text = textOf(sources, argument);
  return text !== undefined && !RAISES.test(sources.source.getText(argument)) && !RAISES.test(text);
}

export function readsTheStream(sources: Sources): boolean {
  return STREAMED.test(sources.source.text);
}

export function catchesEverything(sources: Sources, handler: TSESTree.Node): boolean {
  const text = textOf(sources, handler);
  return text !== undefined && SERVER_ERROR.test(text) && !SELECTS.test(text);
}

export function mountsRoutes(sources: Sources, argument: TSESTree.Node): boolean {
  const text = textOf(sources, argument);
  return text !== undefined && MOUNTS.test(text);
}

export function readsUnparsedBody(sources: Sources, handlers: readonly TSESTree.Node[]): boolean {
  const texts = handlers.map((handler) => textOf(sources, handler));
  const known = texts.filter((text) => text !== undefined);
  return (
    known.length === texts.length &&
    known.some((text) => READS.test(text.replaceAll(QUOTED, ''))) &&
    !known.some((text) => PARSES.test(text) || STREAMED.test(text))
  );
}
