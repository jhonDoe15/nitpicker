import { access } from 'node:fs/promises';
import { setImmediate } from 'node:timers/promises';
import { withEngineNotices } from '../../../../../../shared/engine/notices/notice-scope.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { CODING_STANDARDS } from '../../../../preset/checks/constants.mts';
import type { EslintOptions } from '../../arguments.mts';
import type { EslintFinding } from '../../typed/engine.mts';
import type { BesideLint, TakeBeside } from './beside-lint.mts';

type Carrying = {
  readonly options: EslintOptions;
  readonly inherited: Environment;
  /** Gets the name of the check when the run has to do it on its own. */
  readonly unanswered: string[];
};
type Lint = (takeBeside?: TakeBeside) => Promise<EslintFinding[]>;
type Check = (
  argumentList: readonly string[],
  beside: BesideLint,
  environment: Environment,
) => Promise<{
  readonly findings: readonly EslintFinding[];
  readonly runNotes?: readonly unknown[];
}>;

async function runStandards(
  argumentList: readonly string[],
  beside: BesideLint,
  environment: Environment,
): ReturnType<Check> {
  const [{ runQualityAreaReport }, { parseArguments }] = await Promise.all([
    import('../../../quality-areas-runner.mts'),
    import('../../../quality-areas/arguments.mts'),
  ]);
  const options = { ...parseArguments(argumentList, environment), beside };
  return runQualityAreaReport(options);
}

/** The findings of a run of the check that nothing went wrong in, else undefined. */
async function cleanFindings(
  run: () => ReturnType<Check>,
): Promise<readonly EslintFinding[] | undefined> {
  try {
    const { value, runNotes, failures } = await withEngineNotices(run);
    const notes = [...runNotes, ...failures, ...(value.runNotes ?? [])];
    const isFailed = value.findings.some(({ classification }) => classification === 'tool-error');
    return notes.length === 0 && !isFailed ? value.findings : undefined;
  } catch {
    return undefined;
  }
}

/**
 * Runs the lint, and with it the coding-standards check when the lint carries that one. Both lint the same files, so
 * the engine call of the lint answers the check too, and parses each file once. A check that no engine call took asks
 * the engine itself, as it does without a lint. A check that fails, or that has anything to say beside its findings, is
 * left unanswered: the run then does it on its own, which reports the problem as it would without a lint.
 */
export async function withCarriedStandards(
  { options: { standards }, inherited, unanswered }: Carrying,
  lint: Lint,
  check: Check = runStandards,
): Promise<EslintFinding[]> {
  if (standards === undefined) {
    return lint();
  }
  const asked = Promise.withResolvers<readonly string[] | undefined>();
  const taken = Promise.withResolvers<undefined>();
  const linted = Promise.withResolvers<undefined>();
  async function answered(argumentList: readonly string[], out: string): Promise<boolean> {
    asked.resolve(argumentList);
    await linted.promise;
    try {
      await access(out);
      return true;
    } catch {
      return false;
    }
  }
  async function checked(): Promise<readonly EslintFinding[]> {
    const beside = { answered, told: taken.promise };
    const findings = await cleanFindings(() => check(standards ?? [], beside, inherited));
    asked.resolve(undefined);
    if (findings === undefined) {
      unanswered.push(CODING_STANDARDS);
    }
    return findings ?? [];
  }
  async function take(): Promise<readonly string[] | undefined> {
    const argumentList = await asked.promise;
    taken.resolve(setImmediate(undefined));
    return argumentList;
  }
  const checking = checked();
  const [lintFindings] = await Promise.allSettled([lint(take)]);
  linted.resolve(undefined);
  const standardsFindings = await checking;
  if (lintFindings.status === 'rejected') {
    throw lintFindings.reason;
  }
  return [...lintFindings.value, ...standardsFindings];
}
