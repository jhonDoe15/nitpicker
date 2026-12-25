import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { lintRecipe, type PlanRequest } from '../plan/lint-recipe.mts';
import type { Planned, Project, ReplaceEdit } from '../typed/project-types.mts';
import { declined, replaceEdit } from '../edits/text-edits.mts';
import { productionScope } from '../model/project-model.mts';
import { renameEdits } from '../edits/symbol-rename.mts';
import { symbolReferenceProblem } from '../edits/declines.mts';
import { verifyEdits } from '../edits/verify-edits.mts';

type Removal = { readonly nameNode: TypeScript.Node; readonly edit: ReplaceEdit };

const ts = typescriptApi();

const ALIAS = /^`([^`]+)` is a second exported name for `([^`]+)`/u;

function statementEnd(text: string, statement: TypeScript.Node): number {
  return text[statement.end] === '\n' ? statement.end + 1 : statement.end;
}

function declaredNameOf(statement: TypeScript.Statement): TypeScript.Node | undefined {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations[0]?.name;
  }
  return ts.isTypeAliasDeclaration(statement) ? statement.name : undefined;
}

function statementRemoval(
  name: string,
  sourceFile: TypeScript.SourceFile,
  statement: TypeScript.Statement,
): Removal | undefined {
  const nameNode = declaredNameOf(statement);
  if (nameNode === undefined) {
    return undefined;
  }
  const end = statementEnd(sourceFile.text, statement);
  return { nameNode, edit: replaceEdit(name, [statement.getStart(), end], '') };
}

type ExportList = {
  readonly candidate: TypeScript.ExportDeclaration;
  readonly elements: readonly TypeScript.ExportSpecifier[];
  readonly specifier: TypeScript.ExportSpecifier;
};

function exportWithout(
  name: string,
  text: string,
  { candidate, elements, specifier }: ExportList,
): Removal {
  const kept = elements.filter((element) => element !== specifier).map((e) => e.getText());
  const head = candidate.isTypeOnly ? 'export type' : 'export';
  const replacement = kept.length === 0 ? '' : `${head} { ${kept.join(', ')} };`;
  const end = kept.length === 0 ? statementEnd(text, candidate) : candidate.end;
  return {
    nameNode: specifier.name,
    edit: replaceEdit(name, [candidate.getStart(), end], replacement),
  };
}

function specifierRemoval(
  name: string,
  sourceFile: TypeScript.SourceFile,
  start: number,
): Removal | undefined {
  for (const candidate of sourceFile.statements.filter(ts.isExportDeclaration)) {
    const clause = candidate.exportClause;
    const elements = clause !== undefined && ts.isNamedExports(clause) ? clause.elements : [];
    const specifier = elements.find((element) => element.getStart() === start);
    if (specifier !== undefined && candidate.moduleSpecifier === undefined) {
      return exportWithout(name, sourceFile.text, { candidate, elements, specifier });
    }
  }
  return undefined;
}

function removalOf(
  name: string,
  sourceFile: TypeScript.SourceFile,
  start: number,
): Removal | undefined {
  const statement = sourceFile.statements.find((candidate) => candidate.getStart() === start);
  return statement === undefined
    ? specifierRemoval(name, sourceFile, start)
    : statementRemoval(name, sourceFile, statement);
}

function insideRemoval(edit: ReplaceEdit, removal: ReplaceEdit): boolean {
  return edit.path === removal.path && edit.start >= removal.start && edit.end <= removal.end;
}

type Alias = { readonly alias: string; readonly target: string };

function requestedAlias({ messageId, message }: PlanRequest['message']): Alias | undefined {
  const [, alias, target] = ALIAS.exec(message) ?? [];
  return messageId === 'aliasExport' && alias !== undefined && target !== undefined
    ? { alias, target }
    : undefined;
}

function removalAt(project: Project, name: string, start: number): Removal | undefined {
  const sourceFile = project.sourceFile(name);
  return sourceFile === undefined ? undefined : removalOf(name, sourceFile, start);
}

export function planMessage({ context, project, name, message }: PlanRequest): Planned | undefined {
  const requested = requestedAlias(message);
  if (requested === undefined) {
    return undefined;
  }
  const removal = removalAt(project, name, message.start);
  if (removal === undefined) {
    return declined('the alias has a form --fix does not rewrite');
  }
  const renamed = renameEdits(project, {
    name,
    offset: removal.nameNode.getStart(),
    newName: requested.target,
    accepts: context.accepts,
  });
  if (renamed.declined !== undefined) {
    return renamed;
  }
  const edits = [
    removal.edit,
    ...renamed.edits.filter((edit) => !insideRemoval(edit, removal.edit)),
  ];
  const problem = symbolReferenceProblem(project, { target: name, exportName: requested.alias });
  const unsafe = problem ?? verifyEdits(context, project, edits);
  return unsafe === undefined ? { edits } : { declined: unsafe };
}

export const noCompatibilityShimRecipe = lintRecipe({
  id: 'typescript-no-compatibility-shim',
  ruleId: 'no-compatibility-shim',
  exclusive: true,
  scopeOf: (context) => productionScope(context.inputs),
  planMessage,
});
