import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { type PlanRequest, lintRecipe } from '../plan/lint-recipe.mts';
import type { FixContext, Planned, Project, ReplaceEdit } from '../typed/project-types.mts';
import type { ImporterReference } from '../model/reference-types.mts';
import { declined, replaceEdit } from '../edits/text-edits.mts';
import { productionScope } from '../model/project-model.mts';
import { referencesTo } from '../model/module-references.mts';
import { renameEdits } from '../edits/symbol-rename.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import {
  type TargetOrigin,
  type WrapperDeclaration,
  targetOrigin,
  wrapperDeclaration,
} from './wrapper-target.mts';
import { importSpecifier, keptImport } from '../imports/retarget.mts';
import { removalEdit } from '../reuse/declarations.mts';
import { appendAll } from '../../../../../shared/lists/lists.mts';

import { quoted } from '../../recipes/core/expressions/string-literals.mts';

const ts = typescriptApi();

const MESSAGE = /^`([^`]+)` only forwards its parameters to `([^`]+)`/u;
const EXPORTED = /as ([^ ]+) \}`/u;

function inside(
  edit: ReplaceEdit,
  range: { readonly path: string; readonly start: number; readonly end: number },
) {
  return edit.path === range.path && edit.start >= range.start && edit.end <= range.end;
}

type ImporterRequest = {
  readonly importer: string;
  readonly node: TypeScript.ImportDeclaration;
  readonly element: TypeScript.ImportSpecifier;
  readonly origin: TargetOrigin;
};

function importerEdits(
  context: FixContext,
  project: Project,
  { importer, node, element, origin }: ImporterRequest,
): Planned<ReplaceEdit> {
  const renamed = renameEdits(project, {
    name: importer,
    offset: element.name.getStart(),
    newName: origin.imported,
    accepts: context.accepts,
  });
  if (renamed.declined !== undefined) {
    return renamed;
  }
  const clause = element.parent.parent;
  const kept = element.parent.elements.filter((candidate) => candidate !== element);
  const declaration = { path: importer, start: node.getStart(), end: node.end };
  const uses = renamed.edits.filter((edit) => edit.path === importer && !inside(edit, declaration));
  const rebuilt = keptImport(node, clause, kept);
  const added = `import { ${origin.imported} } from ${quoted(importSpecifier(project, importer, origin.module), "'")};`;
  const text =
    origin.module === importer ? rebuilt : `${rebuilt}${rebuilt === '' ? '' : '\n'}${added}`;
  return { edits: [replaceEdit(importer, [declaration.start, declaration.end], text), ...uses] };
}

type CallerRequest = {
  readonly wrapper: { readonly path: string; readonly exported: string };
  readonly origin: TargetOrigin;
};

function specifierNamed(
  node: TypeScript.ImportDeclaration | undefined,
  exported: string,
): TypeScript.ImportSpecifier | undefined {
  const bindings = node?.importClause?.namedBindings;
  return bindings !== undefined && ts.isNamedImports(bindings)
    ? bindings.elements.find((each) => (each.propertyName ?? each.name).text === exported)
    : undefined;
}

function isOpaque(
  kind: ImporterReference['kind'],
  node: TypeScript.ImportDeclaration | undefined,
): boolean {
  const clause = node?.importClause;
  return kind !== 'import' || clause?.name !== undefined || clause?.namedBindings !== undefined;
}

function callerEdit(
  context: FixContext,
  project: Project,
  { reference, wrapper, origin }: CallerRequest & { readonly reference: ImporterReference },
): Planned<ReplaceEdit> {
  const { importer, kind } = reference;
  const node = ts.isImportDeclaration(reference.node) ? reference.node : undefined;
  const element = specifierNamed(node, wrapper.exported);
  if (node !== undefined && element !== undefined) {
    return importerEdits(context, project, { importer, node, element, origin });
  }
  return isOpaque(kind, node)
    ? declined(`${importer} refers to the wrapper in a form --fix does not retarget`)
    : { edits: [] };
}

function callerEdits(
  context: FixContext,
  project: Project,
  { wrapper, origin }: CallerRequest,
): Planned<ReplaceEdit> {
  const edits: ReplaceEdit[] = [];
  for (const reference of referencesTo(project, wrapper.path)) {
    const planned = callerEdit(context, project, { reference, wrapper, origin });
    if (planned.declined !== undefined) {
      return planned;
    }
    appendAll(edits, planned.edits);
  }
  return { edits };
}

function ownEdits(
  context: FixContext,
  project: Project,
  {
    name,
    declaration,
    origin,
  }: { name: string; declaration: WrapperDeclaration; origin: TargetOrigin },
): Planned<ReplaceEdit> {
  const renamed = renameEdits(project, {
    name,
    offset: declaration.nameNode.getStart(),
    newName: origin.local,
    accepts: context.accepts,
  });
  if (renamed.declined !== undefined) {
    return renamed;
  }
  const statement = {
    path: name,
    start: declaration.statement.getStart(),
    end: declaration.statement.end,
  };
  const uses = renamed.edits.filter((edit) => edit.path === name && !inside(edit, statement));
  return { edits: [removalEdit(name, declaration.statement), ...uses] };
}

type Wrapper = { readonly declaration: WrapperDeclaration; readonly origin: TargetOrigin };

function wrapperIn(project: Project, name: string, message: string): Wrapper | undefined {
  const [, wrapperName] = MESSAGE.exec(message) ?? [];
  const declaration =
    wrapperName === undefined
      ? undefined
      : wrapperDeclaration(project.sourceFile(name), wrapperName);
  const origin =
    declaration === undefined ? undefined : targetOrigin(project, { name, fn: declaration.fn });
  return declaration === undefined || origin === undefined ? undefined : { declaration, origin };
}

function exportedAs({ messageId, message }: PlanRequest['message']): string | undefined {
  return messageId === 'forwardingWrapper' ? EXPORTED.exec(message)?.[1] : undefined;
}

function importersEdits(
  context: FixContext,
  project: Project,
  { exported, name, origin }: { exported: string | undefined; name: string; origin: TargetOrigin },
): Planned<ReplaceEdit> {
  return exported === undefined
    ? { edits: [] }
    : callerEdits(context, project, { wrapper: { path: name, exported }, origin });
}

export function planMessage({ context, project, name, message }: PlanRequest): Planned | undefined {
  const wrapper = wrapperIn(project, name, message.message);
  if (wrapper === undefined) {
    return declined(
      'the target is not a named import or a named export --fix can point callers at',
    );
  }
  const { declaration, origin } = wrapper;
  const exported = exportedAs(message);
  const callers = importersEdits(context, project, { exported, name, origin });
  if (callers.declined !== undefined) {
    return callers;
  }
  const own = ownEdits(context, project, { name, declaration, origin });
  if (own.declined !== undefined) {
    return own;
  }
  const edits = [...own.edits, ...callers.edits];
  const unsafe = verifyEdits(context, project, edits);
  return unsafe === undefined ? { edits } : declined(unsafe);
}

export const noForwardingWrapperRecipe = lintRecipe({
  id: 'typescript-no-forwarding-wrapper',
  ruleId: 'no-forwarding-wrapper',
  typed: true,
  scopeOf: (context) => productionScope(context.inputs),
  planMessage,
});
