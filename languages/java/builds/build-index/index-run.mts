import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { findEngine } from '../../../../shared/engine/engine-binary.mts';
import {
  engineLaunch,
  type EngineEnvironment,
  type EngineHandle,
  type EngineLaunch,
} from '../../../../shared/engine/engine-run.mts';
import { sessionsTurnedOff } from '../../../../shared/engine/module/session/build-sessions.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';
import { once } from '../../../../shared/values/caching/memoized.mts';
import { messageOf } from '../../../../shared/values/readers.mts';

export const INDEX_REPORT = 'build-index.json';

export type PlannedModule = { readonly id: string; readonly needs: readonly string[] };

export type IndexSet = {
  readonly role: 'main' | 'test';
  readonly classes: readonly string[];
  readonly sources: readonly string[];
  readonly generated: readonly string[];
};

export type IndexModule = PlannedModule & {
  readonly published: boolean;
  readonly sets: readonly IndexSet[];
  readonly resources: readonly string[];
};

export type BuildIndex = {
  readonly planned: readonly PlannedModule[];
  readonly modules: readonly IndexModule[];
  readonly report: string;
};

function present(folders: readonly string[]): string[] {
  return [...new Set(folders.filter((folder) => existsSync(folder)))];
}

function request(module: IndexModule): IndexModule {
  return {
    ...module,
    sets: module.sets.map(({ role, classes, sources, generated }) => ({
      role,
      classes: present(classes),
      sources: present(sources),
      generated: present(generated),
    })),
    resources: present(module.resources),
  };
}

function writeInbox(folder: string, { planned, modules, report }: BuildIndex): void {
  for (const [at, module] of modules.entries()) {
    const file = insideFolder(folder, `${String(at)}.index-module.json`, 'index request');
    writeFileSync(file, `${JSON.stringify(request(module))}\n`);
  }
  const plan = { modules: planned.map(({ id, needs }) => ({ id, needs })), report };
  writeFileSync(path.join(folder, 'finish'), `${JSON.stringify(plan)}\n`);
}

export type IndexJoin = () => void;

function orWarning<Value>(step: () => Value): Value | undefined {
  try {
    return step();
  } catch (error) {
    process.emitWarning(`the build index was not written: ${messageOf(error)}`);
    return undefined;
  }
}

export function startedOrWarned(start: () => IndexJoin): IndexJoin {
  const join = orWarning(start);
  return once(() => {
    orWarning(() => join?.());
  });
}

function joined(folder: string, wait: EngineHandle): IndexJoin {
  return () => {
    try {
      const run = wait();
      if (run.status !== 0) {
        process.emitWarning(`the build index was not written: ${run.stderr.trim()}`);
      }
    } finally {
      rmSync(folder, { recursive: true, force: true });
    }
  };
}

export function startIndexBuild(
  build: BuildIndex,
  environment: EngineEnvironment,
  launch: EngineLaunch = engineLaunch({}, 'detached'),
): IndexJoin {
  rmSync(build.report, { force: true });
  const binary = findEngine(environment);
  if (binary === undefined || sessionsTurnedOff(environment) || build.modules.length === 0) {
    return () => undefined;
  }
  const folder = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-build-index-'));
  try {
    mkdirSync(path.dirname(build.report), { recursive: true });
    writeInbox(folder, build);
    return joined(folder, launch(['session', '--inbox', folder], { binary, environment }));
  } catch (error) {
    rmSync(folder, { recursive: true, force: true });
    throw error;
  }
}
