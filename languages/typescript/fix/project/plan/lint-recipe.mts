import { lintRule } from '../model/lint-rule.mts';
import type {
  FixContext,
  FixInputs,
  LintMessage,
  Planned,
  Project,
  ProjectFix,
  ProjectRecipe,
} from '../typed/project-types.mts';
import { layoutOf, withProject } from '../model/project-model.mts';

export type PlanRequest = {
  readonly context: FixContext;
  readonly project: Project;
  readonly name: string;
  readonly message: LintMessage;
};

type LintRecipeSettings = {
  readonly id: string;
  readonly ruleId: string;
  readonly safety?: string;
  readonly scopeOf: (context: FixContext) => (name: string) => boolean;
  readonly optionsOf?: (context: FixContext) => readonly unknown[];
  readonly exclusive?: true;
  readonly typed?: true;
  readonly planMessage: (request: PlanRequest) => Planned | undefined;
};

type FixRequest = {
  readonly rule: string;
  readonly context: FixContext;
  readonly project: Project;
  readonly name: string;
  readonly planMessage: LintRecipeSettings['planMessage'];
  readonly ruleId: string;
  readonly messages: readonly LintMessage[];
};

function isLifted(inputs: FixInputs | undefined, ruleId: string, name: string): boolean {
  const isExcepted = inputs?.isExcepted;
  return isExcepted?.(ruleId, name) === true || isExcepted?.(`nitpicker/${ruleId}`, name) === true;
}

function fixesFor({ rule, context, project, name, planMessage, ruleId, messages }: FixRequest): {
  fixes: ProjectFix[];
  notes: string[];
} {
  const fixes: ProjectFix[] = [];
  const notes: string[] = [];
  for (const message of messages) {
    const planned = planMessage({ context, project, name, message });
    const line = project.lineOf(name, message.start);
    if (planned?.edits !== undefined) {
      fixes.push({ finding: { tool: 'eslint', rule, path: name, line }, edits: planned.edits });
    } else if (planned !== undefined) {
      notes.push(`--fix left ${name}:${String(line)} ${ruleId}: ${planned.declined}`);
    }
  }
  return { fixes, notes };
}

function onePerFile(fixes: readonly ProjectFix[]): ProjectFix[] {
  const touched = new Set<string>();
  return fixes.filter(({ edits }) => {
    const paths = edits.map((edit) => ('path' in edit ? edit.path : edit.from));
    if (paths.some((path) => touched.has(path))) {
      return false;
    }
    for (const path of paths) {
      touched.add(path);
    }
    return true;
  });
}

export function lintRecipe({
  id,
  ruleId,
  safety = 'review',
  scopeOf,
  optionsOf,
  exclusive,
  typed,
  planMessage,
}: LintRecipeSettings): ProjectRecipe {
  const rule = `nitpicker/${ruleId}`;
  return {
    id,
    rules: [{ tool: 'eslint', rule }],
    presets: ['typescript', 'javascript'],
    scope: 'project',
    safety,
    plan(context: FixContext) {
      const inScope = scopeOf(context);
      const lint = {
        ruleId,
        options: optionsOf?.(context) ?? [],
        typesFor: typed === true ? layoutOf(context.inputs) : undefined,
      };
      const names = context.files
        .map(({ path: name }) => name)
        .filter((name) => inScope(name) && !isLifted(context.inputs, ruleId, name));
      return withProject(context, (project) => {
        const found = [...lintRule(project, names, lint)].map(([name, messages]) =>
          fixesFor({ rule, context, project, name, planMessage, ruleId, messages }),
        );
        const fixes = found.flatMap((each) => each.fixes);
        return {
          fixes: exclusive === true ? onePerFile(fixes) : fixes,
          notes: found.flatMap(({ notes }) => notes),
        };
      });
    },
  };
}
