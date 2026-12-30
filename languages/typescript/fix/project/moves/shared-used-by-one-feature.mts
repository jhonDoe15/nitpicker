import path from 'node:path';
import { moduleReferences } from '../model/module-references.mts';
import { layoutOf, withProject } from '../model/project-model.mts';
import type {
  FixContext,
  FixLayout,
  Planned,
  Project,
  ProjectRecipe,
} from '../typed/project-types.mts';
import { planFileMove } from '../edits/file-move.mts';
import { recordPlan } from '../plan/record-plan.mts';
import { graphFindings } from '../../../adapters/dependency-graph/engine-graph/graph-findings.mts';
import { fieldOf, textOf } from '../../../../../shared/values/readers.mts';
import { projectGraph } from '../model/project-graph.mts';
import type { PlanResult } from '../typed/reuse-views.mts';

type FeatureUse = { readonly source: string; readonly directory: string };

const MOVE_INTO = /^Move it into (.+)\.$/u;
const RULE = { tool: 'coupling', rule: 'shared-used-by-one-feature' };

function productionImporters(layout: FixLayout, project: Project, target: string): string[] {
  return project.names.filter(
    (name) =>
      layout.isSourceFile(name) &&
      moduleReferences(project.sourceFile(name)).some(
        ({ specifier }) => specifier !== undefined && project.resolve(specifier, name) === target,
      ),
  );
}

function planMove({
  context,
  project,
  layout,
  entry,
}: {
  readonly context: FixContext;
  readonly project: Project;
  readonly layout: FixLayout;
  readonly entry: FeatureUse;
}): Planned {
  const outside = productionImporters(layout, project, entry.source).find((importer) =>
    path.posix.relative(entry.directory, importer).startsWith('../'),
  );
  if (outside !== undefined) {
    return { declined: `${outside} outside ${entry.directory} imports it` };
  }
  const to = path.posix.join(entry.directory, path.posix.basename(entry.source));
  return planFileMove(context, project, { from: entry.source, to });
}

function featureUses(context: FixContext, project: Project): FeatureUse[] {
  const policy = context.inputs?.headPolicy;
  const findings = graphFindings(
    projectGraph(project),
    { projectRoot: context.projectRoot, policy },
    RULE.tool,
  );
  return findings
    .filter((finding) => fieldOf(finding, 'rule') === RULE.rule)
    .flatMap((finding) => {
      const directory = MOVE_INTO.exec(textOf(fieldOf(finding, 'allowedForm')))?.[1];
      return directory === undefined
        ? []
        : [{ source: textOf(fieldOf(finding, 'path')), directory }];
    });
}

export const sharedUsedByOneFeatureRecipe: ProjectRecipe = {
  id: 'typescript-shared-used-by-one-feature',
  rules: [RULE],
  presets: ['typescript', 'javascript'],
  scope: 'project',
  safety: 'review',
  plan(context) {
    const layout = layoutOf(context.inputs);
    const changed = new Set(context.files.map(({ path: name }) => name));
    return withProject(context, (project) => {
      const result: PlanResult = { fixes: [], notes: [] };
      const entries = featureUses(context, project).filter(({ source }) => changed.has(source));
      for (const entry of entries) {
        const planned = planMove({ context, project, layout, entry });
        const finding = { ...RULE, path: entry.source, line: 1 };
        recordPlan(result, { planned, finding, rule: RULE.rule });
      }
      return result;
    });
  },
};
