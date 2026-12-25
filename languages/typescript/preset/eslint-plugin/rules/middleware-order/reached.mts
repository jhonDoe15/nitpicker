import { readFileSync } from 'node:fs';
import path from 'node:path';
import {
  AST_NODE_TYPES as AST,
  ASTUtils,
  type TSESLint,
  type TSESTree,
} from '@typescript-eslint/utils';
import { isFile } from '../../../../../../shared/filesystem.mts';
import { lastOf } from '../../../../../../shared/lists/lists.mts';
import { isFunctionNode, type Bindings } from './syntax.mts';
import { decodedText } from '../../../../../../shared/source-text/encoding/marked-text.mts';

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
const PARSES = new RegExp(
  [
    /\b(?:express|bodyParser)\s*\.\s*(?:json|urlencoded|raw|text)\s*\(/u,
    /(?:^|[^.\w])(?:json|urlencoded)\s*\(/u,
    /body-?[pP]arser|[fF]ile-?[uU]pload|multipart|multer|busboy|formidable|raw-body/u,
    /\.on\(\s*['"]data['"]|\.pipe\(/u,
  ]
    .map((part) => part.source)
    .join('|'),
  'u',
);
const STREAMED = new RegExp(
  [
    /raw-body|getRawBody|co-body|busboy|formidable|multiparty/u,
    /for\s+await\s*\([^)]*\breq\b/u,
    /\breq(?:uest)?\s*\.\s*on\(\s*['"]data|\breq(?:uest)?\s*\.\s*body\s*=[^=]/u,
  ]
    .map((part) => part.source)
    .join('|'),
  'u',
);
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

function moduleFile(specifier: string, from: string): string | undefined {
  const target = path.resolve(path.dirname(from), specifier);
  const written = target.replace(/\.([mc]?)js(x?)$/u, '.$1ts$2');
  return [written, ...ENDINGS.map((ending) => `${target}${ending}`)].find(isFile);
}

type Pending = { specifier: string; from: string; depth: number };

function moduleText(specifier: string, from: string, depth: number): string | undefined {
  const texts: string[] = [];
  const pending: Pending[] = [{ specifier, from, depth }];
  const seen = new Set<string>();
  for (const next of pending) {
    const file = next.specifier.startsWith('.') ? moduleFile(next.specifier, next.from) : undefined;
    if (file === undefined || seen.has(file)) {
      continue;
    }
    seen.add(file);
    const text = decodedText(readFileSync(file));
    const lines = text.split(/\r\n|\r|\n/u);
    texts.push(lines.filter((line) => !line.trimStart().startsWith('//')).join('\n'));
    const imports = next.depth > 0 ? [...text.matchAll(RELATIVE)] : [];
    for (const imported of imports.flatMap(([, ...groups]) => groups)) {
      pending.push({ specifier: imported, from: file, depth: next.depth - 1 });
    }
  }
  return texts.length === 0 ? undefined : texts.join('\n');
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
  const chain = [argument];
  for (const node of chain) {
    if (node.type === AST.CallExpression) {
      chain.push(node.callee);
    } else if (node.type === AST.MemberExpression) {
      chain.push(node.object);
    }
  }
  return lastOf(chain, argument);
}

function inlineText(sources: Sources, argument: TSESTree.Node): string | undefined {
  const written = sources.source.getText(argument);
  const used = [...sources.bindings].filter(
    ([name, module]) => module.startsWith('.') && written.includes(name),
  );
  const imported = used.map(([, module]) => moduleText(module, sources.filename, 1));
  return imported.includes(undefined) ? undefined : written + imported.join('');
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

function requiredText(sources: Sources, argument: TSESTree.CallExpression): string | undefined {
  const [given] = argument.arguments;
  return given?.type === AST.Literal
    ? moduleText(String(given.value), sources.filename, 2)
    : undefined;
}

function namedText(
  sources: Sources,
  argument: TSESTree.Node,
  root: TSESTree.Identifier,
): string | undefined {
  const module = sources.bindings.get(root.name);
  if (module !== undefined) {
    return packageText(sources, argument, module);
  }
  const value = declared(sources, root);
  return value === undefined
    ? undefined
    : sources.source.getText(argument) + sources.source.getText(value);
}

function singleText(sources: Sources, argument: TSESTree.Node): string | undefined {
  if (argument.type === AST.SpreadElement) {
    return undefined;
  }
  if (isFunctionNode(argument)) {
    return inlineText(sources, argument);
  }
  const root = rootOf(argument);
  if (root.type !== AST.Identifier) {
    return sources.source.getText(argument);
  }
  return root.name === 'require' && argument.type === AST.CallExpression
    ? requiredText(sources, argument)
    : namedText(sources, argument, root);
}

function enqueueElements(pending: TSESTree.Node[], array: TSESTree.ArrayExpression): void {
  for (const element of array.elements.filter((element) => element !== null)) {
    pending.push(element);
  }
}

function textOf(sources: Sources, argument: TSESTree.Node): string | undefined {
  const pending = [argument];
  const texts: (string | undefined)[] = [];
  for (const node of pending) {
    if (node.type === AST.ArrayExpression) {
      enqueueElements(pending, node);
    } else {
      texts.push(singleText(sources, node));
    }
  }
  return texts.includes(undefined) ? undefined : texts.join('');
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
