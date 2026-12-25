import { readFileSync } from 'node:fs';
import { parseForESLint } from '@typescript-eslint/parser';
import { AST_NODE_TYPES, TSESLint, type TSESTree } from '@typescript-eslint/utils';
import { SourceCode as ParsedSourceCode } from 'eslint';
import { resolveModuleSpecifier } from '../../../../modules/module-resolution.mts';
import { childrenOf, descendants } from '../../loops/shapes/loop-shapes.mts';
import type { StampedCache } from '../../react/support/typed-sources.mts';
import { readStamped } from '../../../../modules/stamped-file-cache.mts';
import { nameOf, nameText, type FileContext } from '../../typed/node-views.mts';
import { findVariable, soleDefinition } from '../constant-resolution.mts';
import { defaultExport, namedExport, passesOn, starSource } from './module-exports.mts';
import { decodedText } from '../../../../../../../shared/source-text/encoding/marked-text.mts';

const { DefinitionType } = TSESLint.Scope;
const MAX_HOPS = 8;
const DEFAULT = 'default';
const TYPED_FILE = /\.[cm]?tsx?$/iu;
const PLAIN_TYPED_FILE = /\.[cm]?ts$/iu;

export type Place = { readonly module: FileContext; readonly node: TSESTree.Node };
export type Declaration = {
  readonly module: FileContext;
  readonly definition: TSESLint.Scope.Definition;
};
type DefaultValue = Place & { readonly isDefault: true };
type Declared = Declaration | DefaultValue | { readonly package: string } | undefined;

type Side = 'type' | 'value';
type Wanted = { readonly name: string; readonly side: Side };
type Import = Wanted & { readonly specifier: string };

function isSourceCode(value: unknown): value is TSESLint.SourceCode {
  return value instanceof ParsedSourceCode;
}

type ParsedFile =
  { readonly kind: 'parsed'; readonly sourceCode: unknown } | { readonly kind: 'unusable' };

function parsedFile(filename: string): ParsedFile {
  try {
    const text = decodedText(readFileSync(filename));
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

function linkParents({ ast, visitorKeys }: TSESLint.SourceCode): void {
  for (const node of descendants(ast, visitorKeys, () => false)) {
    for (const child of childrenOf(node, visitorKeys)) {
      Reflect.set(child, 'parent', node);
    }
  }
}

function parsedModule(filename: string): FileContext | undefined {
  const parsed = parsedFile(filename);
  if (parsed.kind !== 'parsed' || !isSourceCode(parsed.sourceCode)) {
    return undefined;
  }
  linkParents(parsed.sourceCode);
  return { sourceCode: parsed.sourceCode, filename };
}

const modules: StampedCache<FileContext | undefined> = new Map();

function importOf(
  { node, type, parent }: TSESLint.Scope.Definition,
  side: Side,
): Import | undefined {
  if (type !== DefinitionType.ImportBinding || parent.type !== AST_NODE_TYPES.ImportDeclaration) {
    return undefined;
  }
  const specifier = parent.source.value;
  if (node.type === AST_NODE_TYPES.ImportDefaultSpecifier) {
    return { specifier, name: DEFAULT, side };
  }
  return node.type === AST_NODE_TYPES.ImportSpecifier
    ? { specifier, name: nameText(node.imported), side }
    : undefined;
}

type Named = { readonly node: TSESTree.Node; readonly side: Side };
type Member = { readonly owner: TSESTree.Node; readonly name: string };

function memberOf(node: TSESTree.Node): Member | undefined {
  if (node.type === AST_NODE_TYPES.TSQualifiedName) {
    return { owner: node.left, name: node.right.name };
  }
  return node.type === AST_NODE_TYPES.MemberExpression &&
    !node.computed &&
    node.property.type === AST_NODE_TYPES.Identifier
    ? { owner: node.object, name: node.property.name }
    : undefined;
}

function namespaceImport(module: FileContext, { node, side }: Named): Import | undefined {
  const member = memberOf(node);
  const definition =
    member?.owner.type === AST_NODE_TYPES.Identifier
      ? soleDefinition(module, member.owner)
      : undefined;
  return member !== undefined &&
    definition?.node.type === AST_NODE_TYPES.ImportNamespaceSpecifier &&
    definition.parent?.type === AST_NODE_TYPES.ImportDeclaration
    ? { specifier: definition.parent.source.value, name: member.name, side }
    : undefined;
}

type Followed =
  | { readonly kind: 'declared'; readonly declared: Declared }
  | { readonly kind: 'import'; readonly module: FileContext; readonly wanted: Import }
  | { readonly kind: 'export'; readonly module: FileContext; readonly wanted: Wanted };

function declared(value: Declared): Followed {
  return { kind: 'declared', declared: value };
}

function definitionOn(
  definitions: readonly TSESLint.Scope.Definition[] = [],
  side: Side,
): TSESLint.Scope.Definition | undefined {
  const [first, ...others] = definitions;
  const [found, ...more] =
    others.length === 0
      ? [first]
      : definitions.filter(({ type }) => (type === DefinitionType.Type) === (side === 'type'));
  return more.length === 0 ? found : undefined;
}

function definedAs(
  module: FileContext,
  definition: TSESLint.Scope.Definition | undefined,
  side: Side,
): Followed {
  if (definition === undefined) {
    return declared(undefined);
  }
  if (definition.type !== DefinitionType.ImportBinding) {
    return declared({ module, definition });
  }
  const wanted = importOf(definition, side);
  return wanted === undefined ? declared(undefined) : { kind: 'import', module, wanted };
}

function localAs(module: FileContext, { name, side }: Wanted): Followed {
  const definitions = findVariable(module, module.sourceCode.ast, name)?.defs;
  return definedAs(module, definitionOn(definitions, side), side);
}

function defaultAs(module: FileContext, side: Side): Followed {
  const value = defaultExport(module);
  const name = nameOf(value) ?? nameOf(value && Reflect.get(value, 'id'));
  if (name !== undefined) {
    return localAs(module, { name, side });
  }
  return declared(value && { module, node: value, isDefault: true });
}

function openModule(specifier: string, from: FileContext): FileContext | undefined {
  const { path } = resolveModuleSpecifier(specifier, from.filename);
  return path === undefined ? undefined : readStamped(modules, path, parsedModule);
}

function passedOn(module: FileContext, wanted: Wanted): Followed {
  const source = starSource(module, wanted.name, openModule);
  return source === undefined ? declared(undefined) : { kind: 'export', module: source, wanted };
}

function exportedAs(module: FileContext, wanted: Wanted): Followed {
  const { name, side } = wanted;
  if (passesOn(module, name)) {
    return passedOn(module, wanted);
  }
  const named = namedExport(module, name);
  if (named?.source !== undefined) {
    const { source: specifier, local } = named;
    return { kind: 'import', module, wanted: { specifier, name: local, side } };
  }
  return named === undefined && name === DEFAULT
    ? defaultAs(module, side)
    : localAs(module, { name: named?.local ?? name, side });
}

function followed(module: FileContext, wanted: Import): Followed {
  const { specifier } = wanted;
  const resolved = resolveModuleSpecifier(specifier, module.filename);
  if (resolved.path === undefined) {
    return declared(resolved.kind === 'package' ? { package: specifier } : undefined);
  }
  const target = readStamped(modules, resolved.path, parsedModule);
  return target === undefined ? declared(undefined) : exportedAs(target, wanted);
}

function firstHop(module: FileContext, named: Named): Followed {
  const { node, side } = named;
  const wanted = namespaceImport(module, named);
  if (wanted !== undefined) {
    return { kind: 'import', module, wanted };
  }
  const definitions =
    node.type === AST_NODE_TYPES.Identifier
      ? findVariable(module, node, node.name)?.defs
      : undefined;
  return definedAs(module, definitionOn(definitions, side), side);
}

export function declarationOf(
  module: FileContext,
  node: TSESTree.Node,
  side: Side = 'value',
): Declared {
  const hops = [firstHop(module, { node, side })];
  for (const hop of hops) {
    if (hop.kind === 'declared') {
      return hop.declared;
    }
    if (hops.length <= MAX_HOPS) {
      hops.push(
        hop.kind === 'export'
          ? exportedAs(hop.module, hop.wanted)
          : followed(hop.module, hop.wanted),
      );
    }
  }
  return undefined;
}

export function declarationAt(
  module: FileContext,
  node: TSESTree.Node,
  side: Side = 'value',
): Declaration | undefined {
  const found = declarationOf(module, node, side);
  return found !== undefined && 'definition' in found ? found : undefined;
}

export function constantValue({ definition }: Declaration): TSESTree.Expression | undefined {
  return definition.type === DefinitionType.Variable &&
    definition.parent.kind === 'const' &&
    definition.node.id.type === AST_NODE_TYPES.Identifier
    ? (definition.node.init ?? undefined)
    : undefined;
}

export function annotationOf(node: TSESTree.Node): TSESTree.TypeNode | undefined {
  return node.type === AST_NODE_TYPES.Identifier ||
    node.type === AST_NODE_TYPES.ObjectPattern ||
    node.type === AST_NODE_TYPES.ArrayPattern
    ? node.typeAnnotation?.typeAnnotation
    : undefined;
}

type Reader = (declaration: Declaration) => TSESTree.Node | undefined;

function placeOf(module: FileContext, node: TSESTree.Node, read: Reader): Place | undefined {
  const found = declarationOf(module, node);
  if (found === undefined || 'package' in found) {
    return undefined;
  }
  if ('isDefault' in found) {
    return found;
  }
  const value = read(found);
  return value && { module: found.module, node: value };
}

export function valueAt(module: FileContext, node: TSESTree.Node): Place | undefined {
  return placeOf(
    module,
    node,
    (found) => annotationOf(found.definition.name) ?? constantValue(found),
  );
}

export function functionAt(module: FileContext, node: TSESTree.Node): Place | undefined {
  return placeOf(module, node, (found) =>
    found.definition.type === DefinitionType.FunctionName
      ? found.definition.node
      : constantValue(found),
  );
}
