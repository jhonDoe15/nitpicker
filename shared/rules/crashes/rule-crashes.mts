import type { Finding } from '../../values/findings.mts';
import { addToGroup } from '../../lists/lists.mts';
import { TROUBLESHOOTING_ANCHORS, withTroubleshooting } from '../../messages/troubleshooting.mts';
import { listedUpTo } from '../../text-order/listed-up-to.mts';

export type RuleCrash = {
  readonly rule: string;
  readonly file: string;
  readonly subject?: string;
  readonly error: unknown;
};

type CrashingRule = { readonly rule: string; readonly analyzerName: string };
type CheckedUnit = { readonly file: string; readonly name: string };

const RULE_CRASHED = 'rule-crashed';
const MAX_NAMED = 3;
const WHOLE_PROJECT = '.';

function crashMessage(crashes: readonly [RuleCrash, ...RuleCrash[]]): string {
  const [{ rule }] = crashes;
  const reasons = new Set(
    crashes.map(({ error }) => (error instanceof Error ? error.message : String(error))),
  );
  const reason = listedUpTo([...reasons], MAX_NAMED);
  const subjects = crashes.flatMap(({ subject }) => (subject === undefined ? [] : [subject]));
  const where = subjects.length === 0 ? '' : ` on ${listedUpTo(subjects, MAX_NAMED)}`;
  const unchecked = subjects.length === 0 ? 'it checked nothing' : 'it did not check that code';
  const escape =
    subjects.length === 0
      ? ''
      : ` Until it is fixed, an exception for \`${rule}\` on the file stops this error.`;
  return (
    `\`${rule}\` crashed${where} (${reason}), so ${unchecked}. The other checks still ran. ` +
    `This is a bug in nitpicker, not in your code: please report it.${escape}`
  );
}

export function crashFindings(crashes: readonly RuleCrash[], analyzerName: string): Finding[] {
  const groups = new Map<string, [RuleCrash, ...RuleCrash[]]>();
  for (const crash of crashes) {
    addToGroup(groups, `${crash.rule}\0${crash.file}`, crash);
  }
  return [...groups.values()].map((group) => ({
    tool: analyzerName,
    rule: RULE_CRASHED,
    path: group[0].file,
    identity: `${RULE_CRASHED}:${group[0].rule}`,
    message: withTroubleshooting(crashMessage(group), TROUBLESHOOTING_ANCHORS.ruleCrashes),
    classification: 'tool-error',
  }));
}

export function perFunction<Unit extends CheckedUnit>(
  units: readonly Unit[],
  { rule, analyzerName }: CrashingRule,
  findingsOf: (unit: Unit) => Finding[],
): Finding[] {
  const crashes: RuleCrash[] = [];
  const findings = units.flatMap((unit) => {
    try {
      return findingsOf(unit);
    } catch (error) {
      crashes.push({ rule, file: unit.file, subject: `\`${unit.name}\``, error });
      return [];
    }
  });
  return [...findings, ...crashFindings(crashes, analyzerName)];
}

export function wholeRule({ rule, analyzerName }: CrashingRule, run: () => Finding[]): Finding[] {
  try {
    return run();
  } catch (error) {
    return crashFindings([{ rule, file: WHOLE_PROJECT, error }], analyzerName);
  }
}
