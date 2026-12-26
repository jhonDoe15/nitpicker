import { runDuplicates } from '../../analysis/python-duplicates.mts';
import { beginRules } from '../../analysis/python-ast-rules.mts';
import { scanImports } from '../../analysis/python-coupling.mts';
import { runImportLinter } from '../../analysis/python-import-linter.mts';
import { structure } from '../../analysis/python-structure.mts';
import { scanTestStrings } from '../../analysis/test-runtime/python-test-runtime.mts';
import { scanDependencies } from '../../dependencies/dependency-findings.mts';
import { collectFacts } from '../../facts/python-facts.mts';
import { typeCheck } from '../../python-types.mts';
import { retimeSlowTests } from '../../test-runs/timing/slow-retime.mts';
import type { ToolContext, ToolOutcome } from '../../typed/context/tool-context-types.mts';
import { run } from '../processes/python-process.mts';
import { test, TestRunError } from '../test-step.mts';
import { whole, type Step } from './run-steps.mts';

type TestSteps = { readonly steps: readonly Step[]; readonly outcome: () => ToolOutcome };

export function testSteps(context: ToolContext): TestSteps {
  let outcome: ToolOutcome = {};
  return {
    steps: [
      whole(() => {
        try {
          outcome = test(context);
        } catch (error) {
          outcome = error instanceof TestRunError ? error.outcome : {};
          throw error;
        }
      }),
      whole(() => {
        retimeSlowTests(context, outcome);
      }),
    ],
    outcome: () => outcome,
  };
}

export function analysisSteps(context: ToolContext): Step[] {
  return [
    () => beginRules(context),
    whole(() => {
      typeCheck(context);
    }),
    whole(() => {
      structure(context);
    }),
    whole(() => {
      runDuplicates(context);
    }),
    whole(() => {
      scanImports(context, run);
      scanTestStrings(context, run);
      scanDependencies(context, run);
    }),
    whole(() => {
      collectFacts(context, run);
    }),
    whole(() => {
      runImportLinter(context, run);
    }),
  ];
}
