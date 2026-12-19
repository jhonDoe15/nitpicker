import type { OxlintPlan } from '../../plan/oxlint-shapes.mts';

export const LINT_COMMAND = 'typescript-lint';

export const LINT_STEP = {
  step: LINT_COMMAND,
  tool: 'eslint',
  label: 'ESLint or the oxlint JavaScript plugin host',
  unchecked: 'The lint rules that run on the engine',
};

export function filesOfRules(plan: OxlintPlan, ids: readonly string[]): string[] {
  const chosen = new Set(ids);
  const files = plan.groups
    .filter((group) => Object.keys(group.rules).some((id) => chosen.has(id)))
    .flatMap((group) => group.files);
  return [...new Set(files)].sort((left, right) => left.localeCompare(right));
}
