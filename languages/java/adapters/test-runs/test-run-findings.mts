import { readSlowTestFindings } from '../test-times/slow-tests.mts';
import { readTestConsoleFindings } from '../test-times/console-findings.mts';
import { readUnrunTestFindings } from './unrun-tests.mts';
import type { JavaFinding } from '../typed/java-values.mts';
import type { ModuleContext } from '../reporting/typed/module-context.mts';

type RunContext = Pick<ModuleContext, 'quick' | 'testTimes' | 'testConsole' | 'manifest'>;

type RunRoots = {
  readonly reportRoot: string;
  readonly projectRoot: string;
  readonly testRoots: readonly string[];
};

export function testRunFindings(
  { quick, testTimes, testConsole, manifest }: RunContext,
  { reportRoot, projectRoot, testRoots }: RunRoots,
): JavaFinding[] {
  if (quick) {
    return [];
  }
  return [
    ...readSlowTestFindings({ reportRoot, projectRoot, testRoots, ...testTimes }),
    ...readTestConsoleFindings({ reportRoot, projectRoot, testRoots }, testConsole),
    ...readUnrunTestFindings({
      reportRoot,
      projectRoot,
      manifest,
      modulePath: testTimes.modulePath,
    }),
  ];
}
