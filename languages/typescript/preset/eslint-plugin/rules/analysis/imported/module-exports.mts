import { AST_NODE_TYPES, type TSESTree } from '@typescript-eslint/utils';
import { appendAll } from '../../../../../../../shared/lists/lists.mts';
import { nameText, type FileContext } from '../../typed/node-views.mts';
import { findVariable } from '../constant-resolution.mts';

const DEFAULT = 'default';
const MAX_FILES = 100;

type NamedExport = { readonly local: string; readonly source: string | undefined };
export type OpenModule = (specifier: string, from: FileContext) => FileContext | undefined;

function statementsOf<Type extends TSESTree.ProgramStatement['type']>(
  { sourceCode }: FileContext,
  type: Type,
) {
  return sourceCode.ast.body.filter(
    (statement): statement is Extract<TSESTree.ProgramStatement, { type: Type }> =>
      statement.type === type,
  );
}

export function namedExport(module: FileContext, name: string): NamedExport | undefined {
  for (const { specifiers, source } of statementsOf(
    module,
    AST_NODE_TYPES.ExportNamedDeclaration,
  )) {
    const found = specifiers.find(({ exported }) => nameText(exported) === name);
    if (found !== undefined) {
      return { local: nameText(found.local), source: source?.value };
    }
  }
  return undefined;
}

export function defaultExport(module: FileContext): TSESTree.Node | undefined {
  return statementsOf(module, AST_NODE_TYPES.ExportDefaultDeclaration)[0]?.declaration;
}

function declaresExport(module: FileContext, name: string): boolean {
  const exported = statementsOf(module, AST_NODE_TYPES.ExportNamedDeclaration).map(
    ({ declaration }) => declaration,
  );
  const definitions = findVariable(module, module.sourceCode.ast, name)?.defs ?? [];
  return definitions.some(({ node, parent }) =>
    exported.some((declaration) => declaration === node || declaration === parent),
  );
}

function starSources(module: FileContext): string[] {
  return statementsOf(module, AST_NODE_TYPES.ExportAllDeclaration)
    .filter(({ exported }) => exported === null)
    .map(({ source }) => source.value);
}

function exportsItself(module: FileContext, name: string): boolean {
  return (
    namedExport(module, name) !== undefined ||
    statementsOf(module, AST_NODE_TYPES.ExportAllDeclaration).some(
      ({ exported }) => exported !== null && nameText(exported) === name,
    ) ||
    declaresExport(module, name)
  );
}

export function passesOn(module: FileContext, name: string): boolean {
  return name !== DEFAULT && starSources(module).length > 0 && !exportsItself(module, name);
}

export function starSource(
  start: FileContext,
  name: string,
  open: OpenModule,
): FileContext | undefined {
  const visited = new Set([start.filename]);
  const sources = starSources(start).map((specifier) => ({ specifier, from: start }));
  for (const { specifier, from } of sources) {
    const target = visited.size > MAX_FILES ? undefined : open(specifier, from);
    if (target === undefined || visited.has(target.filename)) {
      continue;
    }
    if (exportsItself(target, name)) {
      return target;
    }
    visited.add(target.filename);
    appendAll(
      sources,
      starSources(target).map((next) => ({ specifier: next, from: target })),
    );
  }
  return undefined;
}
