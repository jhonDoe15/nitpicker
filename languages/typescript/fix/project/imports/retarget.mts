import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { moduleReferences } from '../model/module-references.mts';
import type { ModuleReference } from '../model/reference-types.mts';
import { reachable } from '../graph/reachable.mts';
import type { ProjectGraph } from '../typed/reuse-views.mts';
import { declined, replaceEdit } from '../edits/text-edits.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import type { FixContext, Project, ReplaceEdit } from '../typed/project-types.mts';
import { fieldOf } from '../../../../../shared/values/readers.mts';

import { quoted } from '../../recipes/core/expressions/string-literals.mts';
import { CODE_FILE } from '../../../../../shared/patterns/file-patterns.mts';

const ts = typescriptApi();
const JS_EXTENSION: Readonly<Record<string, string>> = {
  '.ts': '.js',
  '.tsx': '.js',
  '.mts': '.mjs',
  '.cts': '.cjs',
};

type Retargeted = {
  readonly edits?: readonly ReplaceEdit[];
  readonly declined?: string;
  readonly later?: true;
  readonly touches?: string | undefined;
};

type ImportedName = { readonly name: string; readonly typeOnly: boolean };

type Retarget = {
  readonly from: string;
  readonly target: string;
  readonly entry: string;
};

export type RetargetItem = Retarget & {
  readonly touched: Set<string>;
  readonly graph: ProjectGraph;
};

function specifierFor(from: string, entry: string, style: string): string {
  const base = entry.replace(CODE_FILE, '');
  const relative = path.posix.relative(path.posix.dirname(from), base);
  const bare = relative.startsWith('.') ? relative : `./${relative}`;
  const styleExtension = CODE_FILE.exec(style)?.[0];
  if (styleExtension === undefined) {
    return bare;
  }
  const entryExtension = path.posix.extname(entry);
  const keepsSource = styleExtension.startsWith('.t') || styleExtension === '.mts';
  const extension = keepsSource ? entryExtension : (JS_EXTENSION[entryExtension] ?? entryExtension);
  return `${bare}${extension}`;
}

type Bindings = {
  readonly elements: TypeScript.NodeArray<TypeScript.ImportSpecifier | TypeScript.ExportSpecifier>;
  readonly typeOnly: boolean;
};

function importBindings(clause: TypeScript.ImportClause | undefined): Bindings | undefined {
  if (clause === undefined || clause.name !== undefined) {
    return undefined;
  }
  const { namedBindings } = clause;
  return namedBindings !== undefined && ts.isNamedImports(namedBindings)
    ? { elements: namedBindings.elements, typeOnly: fieldOf(clause, 'isTypeOnly') === true }
    : undefined;
}

function exportBindings(node: TypeScript.ExportDeclaration): Bindings | undefined {
  const clause = node.exportClause;
  return clause !== undefined && ts.isNamedExports(clause)
    ? { elements: clause.elements, typeOnly: node.isTypeOnly }
    : undefined;
}

function bindingsOf(node: TypeScript.Node): Bindings | undefined {
  if (ts.isImportDeclaration(node)) {
    return importBindings(node.importClause);
  }
  return ts.isExportDeclaration(node) ? exportBindings(node) : undefined;
}

export function importedNames(node: TypeScript.Node): ImportedName[] | undefined {
  const bindings = bindingsOf(node);
  return bindings?.elements.map((element) => ({
    name: (element.propertyName ?? element.name).text,
    typeOnly: bindings.typeOnly || element.isTypeOnly,
  }));
}

function exportSymbol(
  project: Project,
  name: string,
  exportName: string,
): TypeScript.Symbol | undefined {
  const checker = project.program.getTypeChecker();
  const file = project.sourceFile(name);
  const module = file === undefined ? undefined : checker.getSymbolAtLocation(file);
  const found =
    module === undefined
      ? undefined
      : checker.getExportsOfModule(module).find((symbol) => symbol.name === exportName);
  const alias = found !== undefined && (found.flags & ts.SymbolFlags.Alias) !== 0;
  return alias ? checker.getAliasedSymbol(found) : found;
}

function missingNames(
  project: Project,
  { target, entry, names }: Omit<Retarget, 'from'> & { readonly names: readonly ImportedName[] },
): ImportedName[] {
  return names.filter(({ name }) => {
    const wanted = exportSymbol(project, target, name);
    return wanted === undefined || exportSymbol(project, entry, name) !== wanted;
  });
}

function entryAppend(
  project: Project,
  {
    entry,
    target,
    missing,
    style,
  }: Omit<Retarget, 'from'> & { readonly missing: readonly ImportedName[]; readonly style: string },
): ReplaceEdit {
  const text = project.read(entry) ?? '';
  const specifier = specifierFor(entry, target, style);
  const values = missing.filter(({ typeOnly }) => !typeOnly).map(({ name }) => name);
  const types = missing.filter(({ typeOnly }) => typeOnly).map(({ name }) => name);
  const lines = [
    ...(values.length === 0
      ? []
      : [`export { ${values.join(', ')} } from ${quoted(specifier, "'")};`]),
    ...(types.length === 0
      ? []
      : [`export type { ${types.join(', ')} } from ${quoted(specifier, "'")};`]),
  ];
  const separator = text === '' || text.endsWith('\n') ? '' : '\n';
  return replaceEdit(entry, [text.length, text.length], `${separator}${lines.join('\n')}\n`);
}

function rewrittenEdits(
  project: Project,
  {
    from,
    target,
    entry,
    references,
    missing,
  }: Retarget & {
    readonly references: readonly ModuleReference[];
    readonly missing: readonly ImportedName[];
  },
): ReplaceEdit[] {
  const style = String(references[0]?.specifier);
  const edits = references
    .map(({ literal }) => literal)
    .filter((literal) => literal !== undefined)
    .map((literal) =>
      replaceEdit(
        from,
        [literal.getStart() + 1, literal.end - 1],
        specifierFor(from, entry, style),
      ),
    );
  return missing.length === 0
    ? edits
    : [...edits, entryAppend(project, { entry, target, missing, style })];
}

function addsCycle(
  graph: ProjectGraph,
  { from, target, entry, adds }: Retarget & { readonly adds: boolean },
): boolean {
  return reachable(graph, entry, from) || (adds && reachable(graph, target, entry));
}

function referencesInto(project: Project, from: string, target: string): ModuleReference[] {
  return moduleReferences(project.sourceFile(from)).filter(
    ({ kind, specifier }) =>
      (kind === 'import' || kind === 'export') &&
      specifier !== undefined &&
      project.resolve(specifier, from) === target,
  );
}

function entryUnavailable(
  context: FixContext,
  { entry, touched }: Pick<RetargetItem, 'entry' | 'touched'>,
): Retargeted | undefined {
  if (touched.has(entry)) {
    return { later: true };
  }
  return context.accepts(entry)
    ? undefined
    : declined(`${entry} is outside the files --fix covers`);
}

export function retargetEdits(
  context: FixContext,
  project: Project,
  { from, target, entry, touched, graph }: RetargetItem,
): Retargeted {
  const references = referencesInto(project, from, target);
  const found = references.map(({ node }) => importedNames(node));
  const names = found.flatMap((each) => each ?? []);
  if (references.length === 0 || found.includes(undefined)) {
    return declined(
      'it imports a default, a namespace or everything, which --fix does not retarget',
    );
  }
  const missing = missingNames(project, { target, entry, names });
  if (addsCycle(graph, { from, target, entry, adds: missing.length > 0 })) {
    return declined(`pointing ${from} at ${entry} would add an import cycle`);
  }
  const unavailable =
    missing.length > 0 ? entryUnavailable(context, { entry, touched }) : undefined;
  if (unavailable !== undefined) {
    return unavailable;
  }
  const all = rewrittenEdits(project, { from, target, entry, references, missing });
  const unsafe = verifyEdits(context, project, all);
  const touches = missing.length > 0 ? entry : undefined;
  return unsafe === undefined ? { edits: all, touches } : declined(unsafe);
}

export function importLine(project: Project, from: string, target: string): number {
  const [reference] = referencesInto(project, from, target);
  return reference === undefined ? 1 : project.lineOf(from, reference.node.getStart());
}

function styleOf(project: Project, name: string): string | undefined {
  const sourceFile = project.sourceFile(name);
  const own =
    sourceFile === undefined
      ? undefined
      : moduleReferences(sourceFile).find(({ specifier }) => specifier?.startsWith('.'));
  return own?.specifier;
}

export function importSpecifier(project: Project, from: string, target: string): string {
  const style =
    styleOf(project, from) ??
    project.names.map((name) => styleOf(project, name)).find((found) => found !== undefined);
  const { moduleResolution } = project.program.getCompilerOptions();
  const nodeNext = [ts.ModuleResolutionKind.Node16, ts.ModuleResolutionKind.NodeNext].some(
    (kind) => kind === moduleResolution,
  );
  return specifierFor(from, target, style ?? (nodeNext ? 'x.js' : 'x'));
}

export function keptImport(
  node: TypeScript.ImportDeclaration,
  clause: TypeScript.ImportClause,
  kept: readonly TypeScript.ImportSpecifier[],
): string {
  const head = fieldOf(clause, 'isTypeOnly') === true ? 'import type ' : 'import ';
  const parts = [
    ...(clause.name === undefined ? [] : [clause.name.text]),
    ...(kept.length === 0 ? [] : [`{ ${kept.map((each) => each.getText()).join(', ')} }`]),
  ];
  return parts.length === 0
    ? ''
    : `${head}${parts.join(', ')} from ${node.moduleSpecifier.getText()};`;
}
