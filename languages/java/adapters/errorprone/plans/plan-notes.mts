import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { NOT_CHECKED_PREFIX } from '../../../../../core/diff/comparison/run-notes/run-notes.mts';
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
const SHOWN_FILES = 10;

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

function handBackMessage(record: unknown, set: string, root: string): string | undefined {
  const entries = listOf(fieldOf(record, 'handedBack')).map((entry) => {
    const file = textOf(fieldOf(entry, 'file') ?? '');
    const shown = root === '' ? file : path.relative(root, file).split(path.sep).join('/');
    return `${shown} (${checksText(textsOf(fieldOf(entry, 'checks')))})`;
  });
  if (entries.length === 0) {
    return undefined;
  }
  const hidden = entries.length - SHOWN_FILES;
  const more = hidden > 0 ? ` and ${String(hidden)} more` : '';
  const files = entries.length === 1 ? 'file' : 'files';
  return (
    `${NOT_CHECKED_PREFIX}some Error Prone checks in ${String(entries.length)} ${files} of ${set}, because the engine ` +
    `cannot check them exactly and Error Prone did not start: ${entries.slice(0, SHOWN_FILES).join(', ')}${more}.`
  );
}

type PlannedSet = { readonly set: string; readonly of: number; readonly root: string };

function planMessageOf(record: unknown, { set, of, root }: PlannedSet): string | undefined {
  const reason = textOf(fieldOf(record, 'reason') ?? '').replace(/\.$/u, '');
  switch (fieldOf(record, 'plan')) {
    case 'none': {
      return (
        handBackMessage(record, set, root) ?? `Error Prone did not start for ${set}: ${reason}.`
      );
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

function planMessage(record: unknown, where: string, root: string): string | undefined {
  const name = fieldOf(record, 'set');
  const of = numberOr(fieldOf(record, 'of'), 0);
  if (typeof name !== 'string' || name === '' || of === 0) {
    return undefined;
  }
  return planMessageOf(record, { set: `${name} of ${where}`, of, root });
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

function moduleNotes({ dir, reportRoot }: PlannedModule, root: string): RunNote[] {
  const where = whereOf(dir);
  const plan = planFileIn(reportRoot);
  if ('unreadable' in plan) {
    const message = `The Error Prone plan of ${where} could not be read: ${plan.unreadable.replace(/\.$/u, '')}.`;
    return [{ tool: 'errorprone', message }];
  }
  return plan.records.flatMap((record) => {
    const message = planMessage(record, where, root);
    return message === undefined ? [] : [{ tool: 'errorprone', message }];
  });
}

/** One run note per source set a module's Error Prone step planned: whether Error Prone started there, and why. */
export function errorPronePlanNotes(modules: readonly PlannedModule[], root = ''): RunNote[] {
  return modules.flatMap((module) => moduleNotes(module, root));
}
