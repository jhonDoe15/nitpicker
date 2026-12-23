import { existsSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { runPermits } from '../../builds/classes/class-permits.mts';
import type { EngineLintHooks } from '../../builds/lint/engine/engine-lint.mts';
import { runJavacLint } from '../../builds/lint/javac-lint-runner.mts';
import { jsonFile } from '../../../../shared/values/json/json-file.mts';

const GUARDS_PLAN = 'guards-plan.json';

type GuardsPlan = { readonly classDirectories?: unknown; readonly lint?: unknown };

function guardsPlan(value: unknown): GuardsPlan {
  if (typeof value !== 'object' || value === null) {
    throw new TypeError(`${GUARDS_PLAN} must hold an object`);
  }
  return value;
}

export function runGuardPlan(
  reportDir: string,
  {
    baselineRoot,
    engine,
  }: { readonly baselineRoot: string | undefined; readonly engine: EngineLintHooks },
): void {
  const planFile = path.join(reportDir, GUARDS_PLAN);
  if (!existsSync(planFile)) {
    return;
  }
  const plan = guardsPlan(jsonFile(planFile, (_, value: unknown) => value ?? undefined));
  runPermits({ classDirectories: plan.classDirectories, reportDir });
  runJavacLint(plan.lint, { reportDir, baselineRoot, engine });
}

function processHooks(): EngineLintHooks {
  return { environment: process.env, log: (text) => process.stderr.write(text) };
}

export function main(
  [reportDir, baselineRoot]: readonly string[],
  engine: EngineLintHooks = processHooks(),
): void {
  if (reportDir === undefined) {
    throw new TypeError('gradle-guards needs <report dir> [<base project root>]');
  }
  runGuardPlan(reportDir, { baselineRoot, engine });
}

if (process.argv[1] !== undefined && realpathSync(process.argv[1]) === import.meta.filename) {
  main(process.argv.slice(2));
}
