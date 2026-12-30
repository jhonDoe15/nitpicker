import { existsSync } from 'node:fs';
import { setImmediate } from 'node:timers/promises';
import { CODING_STANDARDS } from '../../../preset/checks/constants.mts';
import type { EslintOptions } from '../arguments.mts';
import type { EslintFinding } from '../typed/engine.mts';
import type { BesideLint, TakeBeside } from './beside-lint.mts';
import { failedCheck } from './carried-failure.mts';

const FAILED = {
  tool: CODING_STANDARDS,
  rule: 'coding-standards-failed',
  name: 'coding-standards check',
};

type Lint = (takeBeside?: TakeBeside) => Promise<EslintFinding[]>;
type Check = (
  argumentList: readonly string[],
  beside: BesideLint,
) => Promise<readonly EslintFinding[]>;

async function runStandards(
  argumentList: readonly string[],
  beside: BesideLint,
): Promise<readonly EslintFinding[]> {
  const [{ runQualityAreaReport }, { parseArguments }] = await Promise.all([
    import('../../quality-areas-runner.mts'),
    import('../../quality-areas/arguments.mts'),
  ]);
  const options = { ...parseArguments(argumentList, process.env), beside };
  const { findings } = await runQualityAreaReport(options);
  return findings;
}

/**
 * Runs the lint, and with it the coding-standards check when the lint carries that one. Both lint the same files, so
 * the engine call of the lint answers the check too, and parses each file once. A check that no engine call took asks
 * the engine itself, as it does without a lint.
 */
export async function withCarriedStandards(
  { standards }: EslintOptions,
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
    return existsSync(out);
  }
  async function checked(): Promise<readonly EslintFinding[]> {
    try {
      return await check(standards ?? [], { answered, told: taken.promise });
    } catch (failure) {
      return [failedCheck(FAILED, failure)];
    } finally {
      asked.resolve(undefined);
    }
  }
  async function take(): Promise<readonly string[] | undefined> {
    const argumentList = await asked.promise;
    void setImmediate(undefined).then(taken.resolve);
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
