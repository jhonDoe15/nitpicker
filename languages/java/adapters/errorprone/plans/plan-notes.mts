import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import {
  fieldOf,
  listOf,
  messageOf,
  numberOr,
  textOf,
  textsOf,
} from '../../../../../shared/values/readers.mts';

/** A module's report folder and the name the notes give it (`''` or `'.'` for the project itself). */
export type PlannedModule = { readonly dir: string; readonly reportRoot: string };
type RunNote = { readonly tool: string; readonly message: string };

const PLAN_FILE = 'errorprone-plan.json';
const SHOWN_CHECKS = 10;

function whereOf(dir: string): string {
  return dir === '' || dir === '.' ? 'the project' : `module ${dir}`;
}

function checksText(checks: readonly string[]): string {
  const hidden = checks.length - SHOWN_CHECKS;
  const more = hidden > 0 ? ` and ${String(hidden)} more` : '';
  return `${checks.slice(0, SHOWN_CHECKS).join(', ')}${more}`;
}

function narrowedMessage(record: unknown, set: string, of: number): string | undefined {
  const checks = textsOf(fieldOf(record, 'checks'));
  if (checks.length === 0) {
    return undefined;
  }
  const files = `${String(numberOr(fieldOf(record, 'files'), 0))} of ${String(of)} files`;
  const count = `${String(checks.length)} checks the engine does not run`;
  const planned = textsOf(fieldOf(record, 'planned'));
  const why =
    planned.length === 0
      ? ''
      : ` The engine planned only ${checksText(planned)}; no level flags keep only those checks.`;
  return `Error Prone compiled ${files} of ${set} for ${count}: ${checksText(checks)}.${why}`;
}

function planMessage(record: unknown, where: string): string | undefined {
  const name = fieldOf(record, 'set');
  const of = numberOr(fieldOf(record, 'of'), 0);
  if (typeof name !== 'string' || name === '' || of === 0) {
    return undefined;
  }
  const set = `${name} of ${where}`;
  const reason = textOf(fieldOf(record, 'reason') ?? '').replace(/\.$/u, '');
  switch (fieldOf(record, 'plan')) {
    case 'none': {
      return `Error Prone did not start for ${set}: ${reason}.`;
    }
    case 'narrowed': {
      return narrowedMessage(record, set, of);
    }
    case 'whole': {
      return `Error Prone compiled all ${String(of)} files of ${set}: ${reason}.`;
    }
    default: {
      return undefined;
    }
  }
}

type PlanFile = { readonly records: readonly unknown[] } | { readonly unreadable: string };

function planFileIn(reportRoot: string): PlanFile {
  const file = path.join(reportRoot, PLAN_FILE);
  if (!existsSync(file)) {
    return { records: [] };
  }
  try {
    return { records: listOf(JSON.parse(readFileSync(file, 'utf8'))) };
  } catch (error) {
    return { unreadable: messageOf(error) };
  }
}

function moduleNotes({ dir, reportRoot }: PlannedModule): RunNote[] {
  const where = whereOf(dir);
  const plan = planFileIn(reportRoot);
  if ('unreadable' in plan) {
    const message = `The Error Prone plan of ${where} could not be read: ${plan.unreadable.replace(/\.$/u, '')}.`;
    return [{ tool: 'errorprone', message }];
  }
  return plan.records.flatMap((record) => {
    const message = planMessage(record, where);
    return message === undefined ? [] : [{ tool: 'errorprone', message }];
  });
}

/** One run note per source set a module's Error Prone step planned: whether Error Prone started there, and why. */
export function errorPronePlanNotes(modules: readonly PlannedModule[]): RunNote[] {
  return modules.flatMap(moduleNotes);
}
