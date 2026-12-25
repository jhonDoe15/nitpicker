import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { tsconfigTransformFor } from '../preset/tool-configs.mts';
import { PACKAGE_ROOT } from '../../../core/tooling/tool-resolution.mts';
import type { FixFile, FixStep } from '../../../core/fix/typed/fix-types.mts';
import type { LinkedPolicyFile } from '../adapters/typed/tooling.mts';
import { linkPolicyFile } from '../../../core/tooling/policy-links.mts';
import {
  trackTemporaryPath,
  untrackTemporaryPath,
} from '../../../core/tooling/temporary-files.mts';
import { forOlderCompilers } from '../adapters/typecheck/removed-options/inherited-config.mts';
import { selectedEslintRules } from './selection/selected-fixes.mts';
import { newPassBudget, TOOL, writeOutputs, type Reported } from './selection/write-planned.mts';
import { type FixLoop, LOOP_PASSES, loopedFile, type LoopStep } from './eslint-loop/fix-loop.mts';
import { RUN_FILE_PREFIX } from '../../../shared/project-files/folders/entry-digests.mts';
import {
  eslintPolicy,
  type EslintSettings,
  lintPass,
  type LintPass,
} from './eslint-loop/eslint-run.mts';
import type { Bytes } from '../../../core/fix/typed/command-types.mts';
import { fixerError } from '../../../core/fix/tool-steps/commands/fix-command.mts';
import { formatNotes } from '../../../core/fix/tool-steps/fix-notes.mts';
import { readBytes } from '../../../core/fix/tool-steps/fix-files.mts';

type Attempt = {
  readonly linked: LinkedPolicyFile | undefined;
  readonly failure?: unknown;
  readonly rewritten: string[];
  readonly fixedFindings: string[];
  readonly changedMeanwhile: string[];
  readonly unformattable: string[];
  readonly unwritable: string[];
  readonly capped: boolean;
};
type Totals = {
  readonly rewritten: Set<string>;
  readonly fixedFindings: Set<string>;
  readonly changedMeanwhile: Set<string>;
  readonly unformattable: Set<string>;
  readonly unwritable: Set<string>;
  capped: boolean;
};
type PassOutcome = Record<Exclude<keyof Totals, 'capped'>, readonly string[]>;

const MAX_PASSES = 10;

function newTotals(): Totals {
  return {
    rewritten: new Set(),
    fixedFindings: new Set(),
    changedMeanwhile: new Set(),
    unformattable: new Set(),
    unwritable: new Set(),
    capped: false,
  };
}

function addPass(totals: Totals, pass: PassOutcome) {
  for (const [key, values] of [
    ['rewritten', pass.rewritten],
    ['fixedFindings', pass.fixedFindings],
    ['changedMeanwhile', pass.changedMeanwhile],
    ['unformattable', pass.unformattable],
    ['unwritable', pass.unwritable],
  ] as const) {
    for (const value of values) {
      totals[key].add(value);
    }
  }
}

type PassFiles = {
  readonly files: readonly FixFile[];
  readonly before: Bytes;
  readonly outcome: { readonly rewritten: readonly string[] };
  readonly steps: ReadonlyMap<string, LoopStep>;
};

type PassRun = LintPass & { readonly totals: Totals };

function nextFiles(settings: EslintSettings, run: PassFiles): readonly FixFile[] {
  const written = new Set(run.outcome.rewritten);
  if (settings.selectedRules.length > 0) {
    return run.files.filter(({ path: name }) => written.has(name));
  }
  return run.files.filter(({ path: name }) => {
    const step = run.steps.get(name);
    const kept = step?.output === run.before.get(name)?.toString('utf8') || written.has(name);
    return step?.again === true && kept;
  });
}

function looped(loops: Map<string, FixLoop>, before: Bytes, file: Reported) {
  const result = loopedFile(loops.get(file.name), before.get(file.name), file);
  loops.set(file.name, result.step.loop);
  return result;
}

type PassState = {
  readonly run: PassRun;
  readonly selected: boolean;
  readonly budget: ReturnType<typeof newPassBudget>;
  readonly loops: Map<string, FixLoop>;
};

function lintedPass(
  settings: EslintSettings,
  state: PassState,
  files: readonly FixFile[],
): readonly FixFile[] {
  const before = readBytes(settings.projectRoot, files);
  const linted = lintPass(settings, { ...state.run, files });
  const results = linted.map((file) =>
    state.selected ? { reported: file } : looped(state.loops, before, file),
  );
  const reported = results.map((result) => result.reported);
  const outcome = writeOutputs(settings, { before, reported, budget: state.budget });
  addPass(state.run.totals, {
    ...outcome,
    unformattable: reported.filter(({ fatal }) => fatal).map(({ name }) => name),
  });
  const steps = new Map(
    results.flatMap((result) => ('step' in result ? [[result.reported.name, result.step]] : [])),
  );
  return nextFiles(settings, { files, before, outcome, steps });
}

function runPasses(settings: EslintSettings, run: PassRun) {
  const { totals } = run;
  const selected = settings.selectedRules.length > 0;
  const passes = selected ? MAX_PASSES : LOOP_PASSES;
  const state = { run, selected, budget: newPassBudget(), loops: new Map<string, FixLoop>() };
  let files = run.files;
  for (const pass of Array.from({ length: passes }, (_, index) => index + 1)) {
    if (files.length === 0) {
      return;
    }
    files = lintedPass(settings, state, files);
    totals.capped = selected && pass === passes && files.length > 0;
  }
}

function attemptEslintFix(settings: EslintSettings, files: readonly FixFile[]): Attempt {
  const { projectRoot, layout } = settings;
  const totals = newTotals();
  let linked: LinkedPolicyFile | undefined;
  let failure: unknown;
  const worker = trackTemporaryPath(mkdtempSync(path.join(tmpdir(), 'nitpicker-eslint-fix-')));
  try {
    const policyFile = String(eslintPolicy.policyFiles[0]);
    linked = linkPolicyFile(
      path.join(PACKAGE_ROOT, policyFile),
      path.join(projectRoot, `${RUN_FILE_PREFIX}fix-tsconfig.json`),
      forOlderCompilers(tsconfigTransformFor(policyFile, layout)),
    );
    runPasses(settings, { files, linked, totals, workerDirectory: worker });
  } catch (error) {
    failure = error;
  } finally {
    rmSync(worker, { recursive: true, force: true });
    untrackTemporaryPath(worker);
  }
  return {
    linked,
    ...(failure === undefined ? {} : { failure }),
    rewritten: [...totals.rewritten],
    fixedFindings: [...totals.fixedFindings],
    changedMeanwhile: [...totals.changedMeanwhile],
    unformattable: [...totals.unformattable],
    unwritable: [...totals.unwritable],
    capped: totals.capped,
  };
}

function removeLinkedFile(linked: LinkedPolicyFile | undefined): unknown {
  try {
    linked?.remove();
    return undefined;
  } catch (error) {
    return error;
  }
}

export function eslintFixStep(settings: EslintSettings, files: readonly FixFile[]): FixStep {
  const unselected =
    settings.selectedRules.length > 0 && selectedEslintRules(settings.selectedRules).length === 0;
  if (files.length === 0 || unselected) {
    return { toolErrors: [], notes: [], fixedFindings: [] };
  }
  const attempt = attemptEslintFix(settings, files);
  const removalFailure = removeLinkedFile(attempt.linked);
  const failure = attempt.failure ?? removalFailure;
  return {
    toolErrors: failure === undefined ? [] : [fixerError('eslint-fix', failure)],
    fixedFindings: attempt.fixedFindings,
    notes: [
      ...formatNotes(TOOL, {
        rewritten: attempt.rewritten,
        changedMeanwhile: attempt.changedMeanwhile,
        unformattable: attempt.unformattable,
        unwritable: attempt.unwritable,
        keptAsIs: [],
      }),
      ...(attempt.capped
        ? [`${TOOL} stopped after ${String(MAX_PASSES)} passes: selected fixes may still apply`]
        : []),
    ],
  };
}
