import { readFileSync } from 'node:fs';
import path from 'node:path';
import { isFile } from '../../../../../shared/filesystem.mts';
import { fieldOf, listOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';
import type { LintPlan } from '../../typed/lint-plan.mts';
import { javacHome, javacMajor, lintedCategories } from '../engine/lint-categories.mts';
import type { EngineLint } from '../engine/engine-lint.mts';
import {
  capturedWarnings,
  hasUnreadWarnings,
  relocated,
  withoutWarnings,
} from '../lint-output.mts';
import { posix } from '../../javac/lint-staging.mts';
import { captureReason } from './capture-reason.mts';
import { suppressesLint } from './suppressions.mts';

export type CapturedLint = { readonly warnings: string; readonly handed: readonly string[] };
type Capture = {
  readonly stamp: string;
  readonly logs: readonly { log: string; marker: string }[];
};

function captureOf(plan: LintPlan): Capture | undefined {
  const value = plan['capture'];
  const stamp = fieldOf(value, 'stamp');
  const logs = listOf(fieldOf(value, 'logs')).map((entry) => ({
    log: textOf(fieldOf(entry, 'log')),
    marker: textOf(fieldOf(entry, 'marker')),
  }));
  return typeof stamp === 'string' && logs.length > 0 ? { stamp, logs } : undefined;
}

function executed({ stamp, logs }: Capture): boolean {
  return logs.every(
    ({ log, marker }) => isFile(log) && isFile(marker) && readFileSync(marker, 'utf8') === stamp,
  );
}

export function answeredWith(
  engine: EngineLint | undefined,
  sources: readonly string[],
  captured: (files: readonly string[]) => CapturedLint | undefined,
): EngineLint | undefined {
  if (engine === undefined) {
    const whole = captured(sources);
    return whole && { ...whole, needed: [] };
  }
  const rest = engine.handed.length === 0 ? undefined : captured(engine.handed);
  return rest === undefined
    ? engine
    : {
        warnings: engine.warnings + withoutWarnings(rest.warnings, engine.needed),
        handed: rest.handed,
        needed: engine.needed,
      };
}

export function capturedLint(plan: LintPlan, sources: readonly string[]): CapturedLint | undefined {
  const capture = captureOf(plan);
  const home = javacHome(plan.javac);
  if (capture === undefined || home === undefined || !executed(capture)) {
    return undefined;
  }
  if (captureReason(plan) !== undefined) {
    return undefined;
  }
  const log = capture.logs.map(({ log: file }) => readFileSync(file, 'utf8')).join('');
  if (hasUnreadWarnings(log)) {
    return undefined;
  }
  const categories = lintedCategories(plan, numberOr(javacMajor(home), 0));
  const handed = sources.filter((file) => suppressesLint(file, categories));
  const handedSet = new Set(handed);
  const kept = sources.filter((file) => !handedSet.has(file)).map((file) => posix(file));
  const warnings = capturedWarnings(log, { sources: kept, categories });
  return {
    warnings: relocated(warnings, {
      staged: plan.root,
      from: path.relative(plan.root, plan.basedir),
      to: textOf(posix(path.relative(plan.reportRoot, plan.basedir))),
    }),
    handed: [...handed].sort((left, right) => left.localeCompare(right)),
  };
}
