import type { LintPlan } from '../../typed/lint-plan.mts';
import { lintCompiler } from '../../javac/javac-options.mts';

const CHANGES_OUTPUT = ['-XD', '-Xdiags:', '-Xplugin:'];

export function captureReason(plan: LintPlan): string | undefined {
  const changing = lintCompiler(plan).args.find((arg) =>
    CHANGES_OUTPUT.some((name) => arg.startsWith(name)),
  );
  return changing === undefined
    ? undefined
    : `the compiler option ${changing} changes what the project's compile prints`;
}
