import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { resolveCacheDirectory } from '../../../../core/diff/cache/cache-stores.mts';
import { nitpickerCodeFingerprint } from '../../../../core/diff/cache/code-fingerprint.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../shared/engine/engine-run.mts';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { fieldOf, optionalText, parseJson } from '../../../../shared/values/readers.mts';
import type { ToolTask } from '../parallel/concurrent-tools.mts';
import { type CheckInputs, checkInputs, type ModuleInputs } from './check-inputs.mts';
import { pruneEntries, resultStore, type ResultStore } from './stored-results.mts';

export type StoredModule = ModuleInputs & { readonly reportDir: string };
export type CheckedModule = {
  readonly tasks: readonly ToolTask[];
  readonly stored?: StoredModule | undefined;
};
export type Reused = { readonly tasks: readonly ToolTask[]; readonly keep: () => void };

const STORE_VARIABLE = 'NITPICKER_JAVA_RESULT_STORE';
const STORE_FOLDER = 'java-checks';
const SCHEMA = 1;
const KEPT_APART = '.checks';
const LINT_FOLDER = 'nitpicker-lint';
const CHECKS = new Set([
  'runEngineFamilies',
  'runErrorProne',
  'runPmd',
  'runCheckstyle',
  'runStructure',
  'runSpotbugs',
  'runModuleChecks',
  'runFormat',
  'runJdeps',
]);

type Check = {
  readonly id: string;
  readonly task: ToolTask;
  readonly stored: StoredModule;
  readonly inputs: CheckInputs;
};

function withReportDir(value: unknown, from: string, to: string): unknown {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) {
    return value;
  }
  if (Object.getPrototypeOf(value) !== Object.prototype) {
    return value;
  }
  return Object.fromEntries(
    Object.entries(value).map(([name, entry]) => [
      name,
      name === 'reportDir' && entry === from ? to : withReportDir(entry, from, to),
    ]),
  );
}

function apartFolder({ task, stored }: Check): string {
  return path.join(stored.reportDir, KEPT_APART, task.name);
}

function apart(check: Check): ToolTask {
  const { task, stored } = check;
  const folder = apartFolder(check);
  const options = withReportDir(task.options, stored.reportDir, folder) as ToolTask['options'];
  mkdirSync(folder, { recursive: true });
  return {
    ...task,
    options,
    run: ({ spawn }) => {
      task.run({ ...options, spawn: spawn });
    },
  };
}

function keysOf(checks: readonly Check[], binary: string): ReadonlyMap<string, string> {
  const work = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-check-keys-'));
  const request = path.join(work, 'request.json');
  const out = path.join(work, 'keys.json');
  try {
    writeFileSync(
      request,
      JSON.stringify({
        base: SCHEMA,
        checks: checks.map(({ id, inputs }) => ({ name: id, ...inputs })),
      }),
    );
    const run = runEngineSync(['check-keys', '--request', request, '--out', out], { binary });
    if (run.status !== 0) {
      process.stderr.write(`nitpicker: no stored Java results are used: ${run.stderr.trim()}\n`);
      return new Map();
    }
    const keys = fieldOf(parseJson(readFileSync(out, 'utf8')), 'keys');
    return new Map(
      checks.flatMap(({ id }) => {
        const key = optionalText(fieldOf(keys, id));
        return key === undefined ? [] : [[id, key] as const];
      }),
    );
  } finally {
    removeQuietly(work);
  }
}

function forgetLintReuse({ task, stored }: Check): void {
  if (task.name === 'runModuleChecks') {
    rmSync(path.join(stored.module.buildDirectory, LINT_FOLDER), { recursive: true, force: true });
  }
}

function storeOf(modules: readonly CheckedModule[]) {
  const stored = modules.find((module) => module.stored !== undefined)?.stored;
  if (stored === undefined || stored.environment[STORE_VARIABLE] !== 'on') {
    return undefined;
  }
  const { projectRoot, environment } = stored;
  const binary = findEngine(environment);
  const cache = resolveCacheDirectory({ projectRoot, environment });
  return binary === undefined || cache === undefined
    ? undefined
    : { binary, directory: path.join(cache, STORE_FOLDER) };
}

function checksOf(modules: readonly CheckedModule[]): Check[] {
  const code = nitpickerCodeFingerprint();
  return modules.flatMap(({ tasks, stored }) =>
    stored === undefined
      ? []
      : tasks
          .filter((task) => CHECKS.has(task.name))
          .map((task) => ({
            id: `${stored.module.basedir}\0${task.name}`,
            task,
            stored,
            inputs: checkInputs(task, stored, code),
          })),
  );
}

function restored(check: Check, key: string | undefined, store: ResultStore): boolean {
  if (key === undefined || !store.restore(key, check.stored.reportDir)) {
    return false;
  }
  forgetLintReuse(check);
  return true;
}

export function reuseStored(modules: readonly CheckedModule[]): Reused {
  const every = modules.flatMap(({ tasks }) => tasks);
  const open = storeOf(modules);
  if (open === undefined) {
    return { tasks: every, keep: () => undefined };
  }
  const checks = checksOf(modules);
  const keys = keysOf(checks, open.binary);
  const store = resultStore(open.directory);
  pruneEntries(open.directory);
  const missed = checks.filter((check) => !restored(check, keys.get(check.id), store));
  const byTask = new Map(checks.map((check) => [check.task, check]));
  return {
    tasks: every.flatMap((task) => {
      const check = byTask.get(task);
      if (check === undefined) {
        return [task];
      }
      return missed.includes(check) ? [apart(check)] : [];
    }),
    keep: () => {
      for (const check of missed) {
        store.keep(keys.get(check.id), apartFolder(check), check.stored.reportDir);
      }
    },
  };
}
