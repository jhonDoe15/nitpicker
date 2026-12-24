import { createRequire } from 'node:module';
import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { cachedValue } from '../../../../../shared/values/caching/cached-value.mts';
import { latestOnly } from '../../../../../shared/values/caching/latest-only.mts';
import { fieldOf, isPlainObject } from '../../../../../shared/values/readers.mts';
import { childrenOf } from '../../../preset/eslint-plugin/rules/loops/shapes/loop-shapes.mts';
import { isNode, type VisitorKeys } from '../../../preset/eslint-plugin/rules/typed/node-views.mts';

export type ParsedProgram = { readonly ast: TSESTree.Program; readonly visitorKeys: VisitorKeys };
type UnparsableProgram = {
  readonly kind: 'unparsable';
  readonly ast?: undefined;
  readonly visitorKeys?: undefined;
};
export type ProgramResult = ParsedProgram | UnparsableProgram;

type Parser = {
  readonly parse: (text: string, options: object) => unknown;
};
type Estree = { readonly parser: Parser; readonly visitorKeys: unknown };

const load = createRequire(import.meta.url);
const loaded = new Map<string, Estree>();

function isParser(value: unknown): value is Parser {
  return typeof fieldOf(value, 'parse') === 'function';
}

function loadedEstree(): Estree {
  const parserPath = createRequire(load.resolve('typescript-eslint')).resolve(
    '@typescript-eslint/parser',
  );
  return estreeFrom(createRequire(parserPath));
}

export function estreeFrom(fromParser: (id: string) => unknown): Estree {
  const parser: unknown = fromParser('@typescript-eslint/typescript-estree');
  if (!isParser(parser)) {
    throw new TypeError('@typescript-eslint/typescript-estree does not export a parser');
  }
  return {
    parser,
    visitorKeys: fieldOf(fromParser('@typescript-eslint/visitor-keys'), 'visitorKeys'),
  };
}

function isVisitorKeys(value: unknown): value is VisitorKeys {
  return isPlainObject(value);
}

function isProgram(value: unknown): value is TSESTree.Program {
  return isNode(value) && value.type === AST_NODE_TYPES.Program;
}

type ParseInput = { readonly text: string; readonly file: string };

const latestProgram = latestOnly(
  ({ text, file }: ParseInput) => parsedProgram(text, file),
  (left, right) => left.file === right.file && left.text === right.text,
);

export function parseProgram(text: string, file: string): ProgramResult {
  return latestProgram({ text, file });
}

function parsedProgram(text: string, file: string): ProgramResult {
  try {
    const estree = cachedValue(loaded, 'estree', loadedEstree);
    return programOf(estree, { text, file });
  } catch {
    return { kind: 'unparsable' };
  }
}

export function programOf(estree: Estree, { text, file }: ParseInput): ParsedProgram {
  const ast = estree.parser.parse(text, {
    jsx: false,
    sourceType: 'module',
    range: true,
    loc: true,
    comment: true,
    filePath: file,
  });
  const { visitorKeys } = estree;
  if (!(isProgram(ast) && isVisitorKeys(visitorKeys))) {
    throw new TypeError('the parser returned no program');
  }
  return { ast, visitorKeys };
}

export function withParents({ ast, visitorKeys }: ParsedProgram): TSESTree.Node[] {
  const nodes: TSESTree.Node[] = [ast];
  for (const node of nodes) {
    for (const child of childrenOf(node, visitorKeys)) {
      Reflect.set(child, 'parent', node);
      nodes.push(child);
    }
  }
  return nodes;
}
