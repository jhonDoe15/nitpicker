import { existsSync, readFileSync, rmSync } from 'node:fs';
import path from 'node:path';
import type { EngineEnvironment, EngineLaunch } from '../../../../shared/engine/engine-run.mts';
import { fieldOf, listOf, parseJson, textOf, textsOf } from '../../../../shared/values/readers.mts';
import {
  INDEX_REPORT,
  startIndexBuild,
  startedOrWarned,
  type IndexJoin,
  type IndexModule,
  type IndexSet,
} from './index-run.mts';

const PLAN_FILE = 'index-plan.json';
const MODULE_FILE = 'index-module.json';

type Planned = {
  readonly id: string;
  readonly needs: string[];
  readonly report: string | undefined;
};

function jsonIn(file: string): unknown {
  return parseJson(readFileSync(file, 'utf8'));
}

function plannedOf(value: unknown): Planned {
  const report = fieldOf(value, 'report');
  return {
    id: textOf(fieldOf(value, 'id')),
    needs: textsOf(fieldOf(value, 'needs')),
    report: typeof report === 'string' ? report : undefined,
  };
}

function setOf(value: unknown): IndexSet {
  return {
    role: fieldOf(value, 'role') === 'test' ? 'test' : 'main',
    classes: textsOf(fieldOf(value, 'classes')),
    sources: textsOf(fieldOf(value, 'sources')),
    generated: textsOf(fieldOf(value, 'generated')),
  };
}

function compiled({ id, needs, report }: Planned): IndexModule[] {
  const file = report === undefined ? undefined : path.join(report, MODULE_FILE);
  if (file === undefined || !existsSync(file)) {
    return [];
  }
  const written = jsonIn(file);
  return [
    {
      id,
      needs,
      published: fieldOf(written, 'published') === true,
      sets: listOf(fieldOf(written, 'sets')).map(setOf),
      resources: textsOf(fieldOf(written, 'resources')),
    },
  ];
}

function sendGradleBuild(
  reportBase: string,
  environment: EngineEnvironment,
  launch: EngineLaunch | undefined,
): IndexJoin {
  const plan = path.join(reportBase, PLAN_FILE);
  if (!existsSync(plan)) {
    return () => undefined;
  }
  const planned = listOf(fieldOf(jsonIn(plan), 'modules')).map(plannedOf);
  return startIndexBuild(
    { planned, modules: planned.flatMap(compiled), report: path.join(reportBase, INDEX_REPORT) },
    environment,
    launch,
  );
}

export function startGradleIndex(
  reportBase: string,
  environment: EngineEnvironment,
  launch?: EngineLaunch,
): IndexJoin {
  return startedOrWarned(() => {
    rmSync(path.join(reportBase, INDEX_REPORT), { force: true });
    return sendGradleBuild(reportBase, environment, launch);
  });
}
