import { writeFileSync } from 'node:fs';
import type { EngineEnvironment } from '../../../../../shared/engine/engine-run.mts';
import type { EngineSteps } from '../../../../../shared/engine/module/engine-steps.mts';
import type { EngineDiagnostic } from '../engine-diagnostics.mts';
import {
  engineRunFilesOf,
  reportCall,
  selectionOf,
  type ErrorProneEnginePlan,
} from '../errorprone-engine.mts';
import {
  wholeAfter,
  type ErrorProneHooks,
  type SetOutcome,
  type SetRecorder,
} from '../engine-sets.mts';
import { diagnosticsFrom } from '../sets/set-diagnostics.mts';
import type { PlanRecord } from '../skip/plan-record.mts';

/** The engine step of every source set of a module, as one family each, and what to write once they all ran. */
export type ErrorProneFamilies = {
  readonly families: EngineSteps<void>[];
  readonly finish: () => void;
};

type Shared = Omit<SetRecorder, 'record' | 'log'>;

function* diagnosticSteps(file: string, setting: SetRecorder): EngineSteps<EngineDiagnostic[]> {
  const chosen = selectionOf(file, setting);
  if (chosen === undefined) {
    return [];
  }
  const { argumentList, read } = reportCall(chosen.selected, setting);
  const run = yield { argumentList, binary: setting.binary, environment: setting.environment };
  return diagnosticsFrom(read(run), chosen, setting);
}

function* setFamily(
  file: string,
  shared: Shared,
  outcome: (done: SetOutcome) => void,
): EngineSteps<void> {
  const records: PlanRecord[] = [];
  const lines: string[] = [];
  const setting = {
    ...shared,
    record: (item: PlanRecord) => records.push(item),
    log: { write: (text: string) => lines.push(text) },
  };
  let diagnostics: EngineDiagnostic[];
  try {
    diagnostics = yield* diagnosticSteps(file, setting);
  } catch (error) {
    diagnostics = wholeAfter(file, error, setting);
  }
  outcome({ diagnostics, records, lines });
}

/**
 * `errorProneOnEngine` as steps: one family per arguments file, so the source sets of a module join the other
 * families' round in one `java-module` process. The sets' rows and plan records are written, in arguments-file
 * order, by `finish`, which the caller runs once every family has run.
 */
export function errorProneFamilies(
  plan: ErrorProneEnginePlan,
  environment: EngineEnvironment,
  hooks: Pick<ErrorProneHooks, 'log'> = {},
): ErrorProneFamilies {
  const files = engineRunFilesOf(plan, environment, hooks.log);
  if (files === undefined) {
    return { families: [], finish: () => undefined };
  }
  const { reportFile, planFile, binary } = files;
  const shared = { binary, javaHome: plan.javaHome, environment };
  const outcomes: (SetOutcome | undefined)[] = plan.argumentFiles.map(() => undefined);
  return {
    families: plan.argumentFiles.map((file, at) =>
      setFamily(file, shared, (done) => {
        outcomes[at] = done;
      }),
    ),
    finish: () => {
      const sets = outcomes.filter((outcome) => outcome !== undefined);
      for (const line of sets.flatMap((set) => set.lines)) {
        hooks.log?.write(line);
      }
      writeFileSync(reportFile, JSON.stringify(sets.flatMap((set) => set.diagnostics)));
      writeFileSync(planFile, JSON.stringify(sets.flatMap((set) => set.records)));
    },
  };
}
