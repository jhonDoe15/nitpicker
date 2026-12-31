import { readHeadPolicyFile } from '../head-policy.mts';
import { TROUBLESHOOTING_ANCHORS, withTroubleshooting } from '../messages/troubleshooting.mts';
import { describeError } from '../messages/error-chain.mts';
import { withEngineNoticesSync } from '../engine/notices/notice-scope.mts';
import { compactJsonLines, writePieces } from '../values/json/pieces/json-pieces.mts';
import type { CheckArguments, CheckCliInput } from './check-types.mts';

const OPTION_NAMES: Readonly<Record<string, keyof CheckArguments>> = {
  '--check': 'check',
  '--project-root': 'projectRoot',
  '--history-ref': 'historyRef',
  '--baseline-root': 'baselineRoot',
  '--live-root': 'liveRoot',
};

export function parseCheckArguments(
  commandArguments: readonly string[],
  label = 'hygiene',
): CheckArguments {
  const options: CheckArguments = {};
  for (const [index, flag] of commandArguments.entries()) {
    if (index % 2 === 1) {
      continue;
    }
    const name = OPTION_NAMES[flag];
    const value = commandArguments[index + 1];
    if (name === undefined || value === undefined) {
      throw new Error(`Invalid ${label} argument: ${flag}`);
    }
    options[name] = value;
  }
  return options;
}

export function runCheckCli({
  commandArguments,
  stdout,
  stderr,
  environment,
  runCheck,
  label,
}: CheckCliInput): number {
  try {
    const options = parseCheckArguments(commandArguments, label.toLowerCase());
    const { value, failures, runNotes } = withEngineNoticesSync(() =>
      runCheck({ ...options, policy: readHeadPolicyFile(environment) }),
    );
    const findings = [...value, ...failures];
    const report = { findings, ...(runNotes.length === 0 ? {} : { runNotes }) };
    writePieces(compactJsonLines(report), (text) => stdout.write(text));
    stdout.write('\n');
    return 0;
  } catch (error) {
    stderr.write(
      `${withTroubleshooting(`${label} check failed: ${describeError(error)}`, TROUBLESHOOTING_ANCHORS.analyzerCrashed)}\n`,
    );
    return 2;
  }
}
