import type TypeScript from 'typescript';
import { required } from '../../../../../shared/values/required.mts';
import { importSpecifier } from '../imports/retarget.mts';
import { withProject } from '../model/project-model.mts';
import type {
  FixContext,
  Planned,
  Project,
  ProjectFix,
  ProjectRecipe,
  ReplaceEdit,
} from '../typed/project-types.mts';
import { declined } from '../edits/text-edits.mts';
import { verifyEdits } from '../edits/verify-edits.mts';
import { projectGraph } from '../model/project-graph.mts';
import type { ProjectGraph, ToolFinding } from '../typed/reuse-views.mts';
import { reachable } from '../graph/reachable.mts';
import { findingLine, reuseFindingsFor } from './reuse-findings.mts';
import { declarationOf, exportKeywordEdit, importInsertion, removalEdit } from './declarations.mts';
import type { Declaration } from './declarations.mts';

import { quoted } from '../../recipes/core/expressions/string-literals.mts';

const RULE = 'duplicate-definition';

type Canonical = { readonly path: string; readonly declaration: Declaration };

export function canonicalOf(
  project: Project,
  copies: readonly string[],
  symbol: string,
): Canonical | undefined {
  const found = copies.flatMap((path) => {
    const declaration = declarationOf(project.sourceFile(path), symbol);
    return declaration === undefined ? [] : [{ path, declaration }];
  });
  const exported = found.filter(({ declaration }) => declaration.exported);
  return (exported.length === 0 ? found : exported).reduce<Canonical | undefined>(
    (best, each) => (best === undefined || each.path.localeCompare(best.path) < 0 ? each : best),
    undefined,
  );
}

function importLine({
  kind,
  symbol,
  specifier,
}: {
  readonly kind: string;
  readonly symbol: string;
  readonly specifier: string;
}): string {
  return kind === 'type'
    ? `import type { ${symbol} } from ${quoted(specifier, "'")};`
    : `import { ${symbol} } from ${quoted(specifier, "'")};`;
}

function replacementEdits({
  path,
  sourceFile,
  own,
  line,
  reexport,
}: {
  readonly path: string;
  readonly sourceFile: TypeScript.SourceFile;
  readonly own: Declaration;
  readonly line: string;
  readonly reexport: string;
}): ReplaceEdit[] {
  if (own.exported) {
    return [removalEdit(path, own.statement, `${line}\n${reexport}`)];
  }
  const removal = removalEdit(path, own.statement);
  const insertion = importInsertion(path, sourceFile, line);
  const touching = insertion.start >= removal.start && insertion.start <= removal.end;
  return touching ? [removalEdit(path, own.statement, line)] : [removal, insertion];
}

function declineReason(
  context: FixContext,
  {
    finding,
    canonical,
    graph,
  }: {
    readonly finding: ToolFinding;
    readonly canonical: Canonical;
    readonly graph: ProjectGraph;
  },
): string | undefined {
  if (reachable(graph, canonical.path, finding.path)) {
    return `${canonical.path} imports ${finding.path}, so importing it would add a cycle`;
  }
  const covered = [finding.path, canonical.path].every((name) => context.accepts(name));
  return covered ? undefined : 'a copy sits in a file --fix does not cover';
}

function exportEdits(canonical: Canonical): ReplaceEdit[] {
  return canonical.declaration.exported
    ? []
    : [
        exportKeywordEdit(
          canonical.path,
          canonical.declaration.statement.getSourceFile(),
          canonical.declaration.statement,
        ),
      ];
}

export function copyEdits(
  context: FixContext,
  project: Project,
  {
    finding,
    canonical,
    graph,
  }: { readonly finding: ToolFinding; readonly canonical: Canonical; readonly graph: ProjectGraph },
): Planned {
  const { path, symbol } = finding;
  const own = declarationOf(project.sourceFile(path), symbol);
  if (own === undefined) {
    return declined(`${finding.symbol} is not a plain top-level declaration`);
  }
  const reason = declineReason(context, { finding, canonical, graph });
  if (reason !== undefined) {
    return declined(reason);
  }
  const sourceFile = own.statement.getSourceFile();
  const specifier = importSpecifier(project, path, canonical.path);
  const line = importLine({ kind: own.kind, symbol, specifier });
  const reexport = own.kind === 'type' ? `export type { ${symbol} };` : `export { ${symbol} };`;
  const edits = [
    ...replacementEdits({ path, sourceFile, own, line, reexport }),
    ...exportEdits(canonical),
  ];
  const unsafe = verifyEdits(context, project, edits);
  return unsafe === undefined ? { edits } : declined(unsafe);
}

export const duplicateDefinitionRecipe: ProjectRecipe = {
  id: 'typescript-duplicate-definition',
  rules: [{ tool: 'structure', rule: RULE }],
  presets: ['typescript', 'javascript'],
  scope: 'project',
  safety: 'review',
  plan(context) {
    const changed = new Set(context.files.map(({ path }) => path));
    const found = reuseFindingsFor(context, RULE);
    const copiesOf = Map.groupBy(found, ({ identity }) => identity);
    return withProject(context, (project) => {
      const graph = projectGraph(project);
      const fixes: ProjectFix[] = [];
      const notes: string[] = [];
      for (const finding of found.filter(({ path }) => changed.has(path))) {
        const copies = required(copiesOf.get(finding.identity), 'copies of the finding').map(
          ({ path }) => path,
        );
        const canonical = canonicalOf(project, copies, finding.symbol);
        if (canonical === undefined || canonical.path === finding.path) {
          continue;
        }
        const planned = copyEdits(context, project, { finding, canonical, graph });
        const line = findingLine(finding);
        if (planned.edits === undefined) {
          notes.push(`--fix left ${finding.path}:${String(line)} ${RULE}: ${planned.declined}`);
        } else {
          fixes.push({
            finding: { tool: finding.tool, rule: RULE, path: finding.path, line },
            edits: planned.edits,
          });
        }
      }
      return { fixes, notes };
    });
  },
};
