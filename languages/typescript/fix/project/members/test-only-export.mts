import path from 'node:path';
import type TypeScript from 'typescript';
import { typescriptApi } from '../../../adapters/typed/typescript-program.mts';
import { importSpecifier } from '../imports/retarget.mts';
import { moduleReferences } from '../model/module-references.mts';
import { withProject } from '../model/project-model.mts';
import { removalEdit } from '../reuse/declarations.mts';
import type {
  FixContext,
  Planned,
  Project,
  ProjectEdit,
  ProjectFix,
  ProjectRecipe,
} from '../typed/project-types.mts';
import { declined } from '../edits/text-edits.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import { fullLayoutOf } from '../typed/reuse-views.mts';
import { existingRoots } from '../../../preset/layout.mts';
import { pathBelowRoot } from '../../../preset/layout/source-root/root-paths.mts';
import { loadPackages } from '../../../preset/unused-api/workspace/packages.mts';
import type { FullLayout } from '../typed/reuse-views.mts';
import { repointImport } from './repoint-import.mts';
import {
  CODE_FILE,
  TEST_SUPPORT_FOLDER_PATH,
} from '../../../../../shared/patterns/file-patterns.mts';
import { IDENTIFIER_WORDS } from '../../../../../shared/patterns/text-patterns.mts';

const ts = typescriptApi();

const RULE = { tool: 'dead-code', rule: 'test-only-export' };

type Named = { readonly name: string; readonly nameNode: TypeScript.Node };

type Exported = Named & { readonly statement: TypeScript.Statement };

function exportedDeclarations(sourceFile: TypeScript.SourceFile | undefined): Exported[] {
  return (sourceFile?.statements ?? []).flatMap((statement) => {
    const isExported = (
      (ts.canHaveModifiers(statement) ? ts.getModifiers(statement) : undefined) ?? []
    ).some(({ kind }) => kind === ts.SyntaxKind.ExportKeyword);
    const declared = isExported ? declarationNames(statement) : [];
    return declared.map((named) => ({ ...named, statement }));
  });
}

export function declarationNames(statement: TypeScript.Statement): Named[] {
  if (ts.isVariableStatement(statement)) {
    return statement.declarationList.declarations.flatMap(({ name }) =>
      ts.isIdentifier(name) ? [{ name: name.text, nameNode: name }] : [],
    );
  }
  const named =
    ts.isFunctionDeclaration(statement) ||
    ts.isClassDeclaration(statement) ||
    ts.isTypeAliasDeclaration(statement) ||
    ts.isInterfaceDeclaration(statement);
  return named && statement.name !== undefined
    ? [{ name: statement.name.text, nameNode: statement.name }]
    : [];
}

function judge(
  project: Project,
  {
    name,
    nameNode,
    layout,
  }: { readonly name: string; readonly nameNode: TypeScript.Node; readonly layout: FullLayout },
): { readonly testOnly: boolean; readonly local: boolean } {
  const refs = (project.service.findReferences(project.absolute(name), nameNode.getStart()) ?? [])
    .flatMap(({ references }) => references)
    .map((reference) => project.nameOf(reference.fileName));
  const others = refs.flatMap((file) => (file !== undefined && file !== name ? [file] : []));
  function isTest(file: string): boolean {
    return (
      layout.isTestFile(file) || layout.isTestPath(file) || TEST_SUPPORT_FOLDER_PATH.test(file)
    );
  }
  return {
    testOnly: others.length > 0 && others.every(isTest),
    local: refs.filter((file) => file === name).length > 1,
  };
}

function supportPath(context: FixContext, name: string): string {
  const layout = fullLayoutOf(context.inputs);
  if (layout.colocatedTests) {
    return path.posix.join(path.posix.dirname(name), 'test-support', path.posix.basename(name));
  }
  const [testRoot = layout.testRoots[0] ?? ''] = existingRoots(
    context.projectRoot,
    layout.testRoots,
  );
  return path.posix.join(testRoot, 'test-support', pathBelowRoot(layout.sourceRoots, name));
}

function importsFor(
  project: Project,
  { name, target, text }: { readonly name: string; readonly target: string; readonly text: string },
): string[] {
  const used = new Set(text.match(IDENTIFIER_WORDS));
  return moduleReferences(project.sourceFile(name))
    .filter(({ kind }) => kind === 'import')
    .flatMap(({ node, specifier }) => {
      if (!ts.isImportDeclaration(node) || specifier === undefined) {
        return [];
      }
      const clause = node.importClause;
      const bindings = clause?.namedBindings;
      const locals = [
        ...(clause?.name === undefined ? [] : [clause.name.text]),
        ...(bindings !== undefined && ts.isNamedImports(bindings)
          ? bindings.elements.map((e) => e.name.text)
          : []),
        ...(bindings !== undefined && ts.isNamespaceImport(bindings) ? [bindings.name.text] : []),
      ];
      if (!locals.some((local) => used.has(local))) {
        return [];
      }
      const module = project.resolve(specifier, name);
      const rebased = module === undefined && !specifier.startsWith('.') ? specifier : undefined;
      const next =
        rebased ?? (module === undefined ? undefined : importSpecifier(project, target, module));
      return next === undefined
        ? []
        : [node.getText().replace(node.moduleSpecifier.getText(), () => `'${next}'`)];
    });
}

type MovedStatements = {
  readonly name: string;
  readonly target: string;
  readonly statements: readonly TypeScript.Statement[];
};

function keptNeighbour(
  statement: TypeScript.Statement,
  symbols: readonly string[],
): string | undefined {
  if (!ts.isVariableStatement(statement)) {
    return undefined;
  }
  return statement.declarationList.declarations
    .map(({ name }) => name)
    .find((name) => !(ts.isIdentifier(name) && symbols.includes(name.text)))
    ?.getText();
}

function sharedStatement(exports: readonly Exported[]): string | undefined {
  const symbols = exports.map(({ name }) => name);
  return exports
    .map(({ name, statement }) => ({ name, kept: keptNeighbour(statement, symbols) }))
    .filter(({ kept }) => kept !== undefined)
    .map(
      ({ name, kept }) =>
        `${name} is declared in one statement with ${String(kept)}, which has to stay`,
    )
    .at(0);
}

function movedText(project: Project, { name, target, statements }: MovedStatements): string {
  const text = statements.map((statement) => statement.getText()).join('\n\n');
  const header = importsFor(project, { name, target, text });
  return `${[...header, ''].join('\n')}${text}\n`;
}

function targetProblem(context: FixContext, project: Project, target: string): string | undefined {
  return context.accepts(target) && project.read(target) === undefined
    ? undefined
    : `${target} is taken or outside the files --fix covers`;
}

function planModule(
  context: FixContext,
  project: Project,
  { name, exports }: { readonly name: string; readonly exports: readonly Exported[] },
): Planned {
  const symbols = exports.map((exported) => exported.name);
  const statements = [...new Set(exports.map(({ statement }) => statement))];
  const target = supportPath(context, name);
  const problem = sharedStatement(exports) ?? targetProblem(context, project, target);
  if (problem !== undefined) {
    return declined(problem);
  }
  const created: ProjectEdit = {
    type: 'write',
    path: target,
    text: movedText(project, { name, target, statements }),
  };
  const removals = statements.map((statement) => removalEdit(name, statement));
  const repoints = repointImport(context, project, { from: name, target, symbols });
  if (repoints.declined !== undefined) {
    return repoints;
  }
  const edits: ProjectEdit[] = [created, ...removals, ...repoints.edits];
  const unsafe = verifyEdits(context, project, edits);
  return unsafe === undefined ? { edits } : declined(unsafe);
}

function packagesOf(context: FixContext): ReturnType<typeof loadPackages> {
  return loadPackages(context.projectRoot, fullLayoutOf(context.inputs));
}

export const testOnlyExportRecipe: ProjectRecipe = {
  id: 'typescript-test-only-export',
  rules: [RULE],
  presets: ['typescript', 'javascript'],
  scope: 'project',
  safety: 'review',
  plan(context) {
    const layout = fullLayoutOf(context.inputs);
    const packages = packagesOf(context);
    const candidates = context.files
      .map(({ path: name }) => name)
      .filter(
        (name) =>
          CODE_FILE.test(name) &&
          layout.isSourceFile(name) &&
          !TEST_SUPPORT_FOLDER_PATH.test(name) &&
          !packages.packageOf(path.join(context.projectRoot, name))?.published &&
          !context.inputs?.isExcepted?.('test-only-export', name),
      );
    return withProject(context, (project) => {
      const fixes: ProjectFix[] = [];
      const notes: string[] = [];
      for (const name of candidates) {
        const judged = exportedDeclarations(project.sourceFile(name)).map((exported) => ({
          ...exported,
          ...judge(project, { name, nameNode: exported.nameNode, layout }),
        }));
        const testOnly = judged.filter((entry) => entry.testOnly);
        const [first] = testOnly;
        if (first === undefined) {
          continue;
        }
        const line = project.lineOf(name, first.nameNode.getStart());
        const local = testOnly.find((entry) => entry.local);
        const planned: Planned =
          local === undefined
            ? planModule(context, project, { name, exports: testOnly })
            : declined(`${local.name} is also used inside ${name}`);
        if (planned.edits === undefined) {
          notes.push(`--fix left ${name}:${String(line)} test-only-export: ${planned.declined}`);
        } else {
          fixes.push({ finding: { ...RULE, path: name, line }, edits: planned.edits });
        }
      }
      return { fixes, notes };
    });
  },
};
