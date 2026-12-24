import { readFileSync } from 'node:fs';
import { parseForESLint } from '@typescript-eslint/parser';
import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { SourceCode as ParsedSourceCode } from 'eslint';
import { resolveModuleSpecifier as untypedResolve } from '../../../../modules/module-resolution.mts';
import { readStamped, type StampedCache } from '../../react/support/typed-sources.mts';
import { nameText, type FileContext } from '../../typed/node-views.mts';
import { findVariable, soleDefinition } from '../constant-resolution.mts';

type Resolution = { readonly kind: string; readonly path?: string };

const resolveModuleSpecifier: (written: string, containingFile: string) => Resolution =
  untypedResolve;
const { DefinitionType } = TSESLint.Scope;
const MAX_HOPS = 8;
const TYPED_FILE = /\.[cm]?tsx?$/iu;
const PLAIN_TYPED_FILE = /\.[cm]?ts$/iu;

export type Place = { readonly module: FileContext; readonly node: TSESTree.Node };
export type Declaration = {
  readonly module: FileContext;
  readonly definition: TSESLint.Scope.Definition;
};
type Declared = Declaration | { readonly package: string } | undefined;

type Import = { readonly specifier: string; readonly name: string };

function isSourceCode(value: unknown): value is TSESLint.SourceCode {
  return value instanceof ParsedSourceCode;
}

type ParsedFile =
  { readonly kind: 'parsed'; readonly sourceCode: unknown } | { readonly kind: 'unusable' };

function parsedFile(filename: string): ParsedFile {
  try {
    const text = readFileSync(filename, 'utf8');
    const parsed = parseForESLint(text, {
      filePath: TYPED_FILE.test(filename) ? filename : `${filename}.tsx`,
      ecmaFeatures: { jsx: !PLAIN_TYPED_FILE.test(filename) },
      comment: true,
      loc: true,
      range: true,
      tokens: true,
      onUnsupportedTypeScriptVersion: 'ignore',
    });
    const sourceCode: unknown = Reflect.construct(ParsedSourceCode, [{ ...parsed, text }]);
    return { kind: 'parsed', sourceCode };
  } catch {
    return { kind: 'unusable' };
  }
}

function parsedModule(filename: string): FileContext | undefined {
  const parsed = parsedFile(filename);
  return parsed.kind === 'parsed' && isSourceCode(parsed.sourceCode)
    ? { sourceCode: parsed.sourceCode, filename }
    : undefined;
}

const modules: StampedCache<FileContext | undefined> = new Map();

function importOf({ node, type, parent }: TSESLint.Scope.Definition): Import | undefined {
  if (
    type !== DefinitionType.ImportBinding ||
    node.type !== AST_NODE_TYPES.ImportSpecifier ||
    parent.type !== AST_NODE_TYPES.ImportDeclaration
  ) {
    return undefined;
  }
  return { specifier: parent.source.value, name: nameText(node.imported) };
}

type NamedExport = { readonly local: string; readonly source: string | undefined };

function namedExport({ sourceCode }: FileContext, name: string): NamedExport | undefined {
  const statements = sourceCode.ast.body.filter(
    (statement) => statement.type === AST_NODE_TYPES.ExportNamedDeclaration,
  );
  for (const { specifiers, source } of statements) {
    const found = specifiers.find(({ exported }) => nameText(exported) === name);
    if (found !== undefined) {
      return { local: nameText(found.local), source: source?.value };
    }
  }
  return undefined;
}

type Followed =
  | { readonly kind: 'declared'; readonly declared: Declared }
  | { readonly kind: 'import'; readonly module: FileContext; readonly wanted: Import };

function declared(value: Declared): Followed {
  return { kind: 'declared', declared: value };
}

function definedAs(module: FileContext, definition: TSESLint.Scope.Definition): Followed {
  if (definition.type !== DefinitionType.ImportBinding) {
    return declared({ module, definition });
  }
  const wanted = importOf(definition);
  return wanted === undefined ? declared(undefined) : { kind: 'import', module, wanted };
}

function exportedAs(module: FileContext, name: string): Followed {
  const { local, source } = namedExport(module, name) ?? { local: name, source: undefined };
  if (source !== undefined) {
    return { kind: 'import', module, wanted: { specifier: source, name: local } };
  }
  const definitions = findVariable(module, module.sourceCode.ast, local)?.defs;
  const [definition, ...others] = definitions ?? [];
  return definition === undefined || others.length > 0
    ? declared(undefined)
    : definedAs(module, definition);
}

function followed(module: FileContext, { specifier, name }: Import): Followed {
  const resolved = resolveModuleSpecifier(specifier, module.filename);
  if (resolved.path === undefined) {
    return declared(resolved.kind === 'package' ? { package: specifier } : undefined);
  }
  const target = readStamped(modules, resolved.path, parsedModule);
  return target === undefined ? declared(undefined) : exportedAs(target, name);
}

export function declarationOf(module: FileContext, identifier: TSESTree.Identifier): Declared {
  const definition = soleDefinition(module, identifier);
  const hops = [definition === undefined ? declared(undefined) : definedAs(module, definition)];
  for (const hop of hops) {
    if (hop.kind === 'declared') {
      return hop.declared;
    }
    if (hops.length <= MAX_HOPS) {
      hops.push(followed(hop.module, hop.wanted));
    }
  }
  return undefined;
}

export function declarationAt(module: FileContext, node: TSESTree.Node): Declaration | undefined {
  const found = node.type === AST_NODE_TYPES.Identifier ? declarationOf(module, node) : undefined;
  return found !== undefined && 'definition' in found ? found : undefined;
}

export function constantValue({ definition }: Declaration): TSESTree.Expression | undefined {
  return definition.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier
    ? (definition.node.init ?? undefined)
    : undefined;
}
