import path from 'node:path';
import { pmdLog, type CrashNote } from '../pmd-rule-crashes.mts';

type NotRun = { readonly identity: string; readonly message: string };

const RULE_NOT_RUN = 'rule-not-run';
const CLI_LINE = String.raw`^\[[^\]\n]*\] (?:ERROR|WARN) net\.sourceforge\.pmd\.cli - `;

function cliLines(message: string): RegExp {
  return new RegExp(`${CLI_LINE}${message}`, 'gmu');
}

const REFUSED = cliLines(
  String.raw`Exception while initializing rule (?<rule>\S+), the rule will not be run: (?<reason>.+)`,
);
const REMOVED = cliLines(String.raw`Removed misconfigured rule: (?<rule>\S+) cause: (?<reason>.+)`);
const REJECTED = cliLines(String.raw`Cannot load ruleset (?<file>.+?): (?<reason>.+)`);
const UNTELLING_REASON =
  /^(?:(?:An|\d+) XML validation errors? occurred$|Error \(XML parsing\) at )/u;
const MARKED_CAUSE = /^\s*\^+ (?<cause>.+)$/gmu;
const EXCEPTION_CLASS = /^(?:[\w$]+\.)+[\w$]*(?:Exception|Error): /u;

function reasonOf(text: string): string {
  return text.trim().replace(EXCEPTION_CLASS, '');
}

function refusedRules(log: string): NotRun[] {
  return [REFUSED, REMOVED].flatMap((pattern) =>
    [...log.matchAll(pattern)].map((match) => {
      const rule = String(match.groups?.['rule']);
      const reason = reasonOf(String(match.groups?.['reason']));
      return {
        identity: `${RULE_NOT_RUN}:${rule}`,
        message: `PMD did not run the rule ${rule}, so this report has no findings from it: ${reason}`,
      };
    }),
  );
}

function markedCause(log: string): string | undefined {
  return [...log.matchAll(MARKED_CAUSE)].at(-1)?.groups?.['cause'];
}

function rejectedRulesets(log: string): NotRun[] {
  return [...log.matchAll(REJECTED)].map((match) => {
    const name = path.posix.basename(String(match.groups?.['file']).replaceAll('\\', '/'));
    const stated = reasonOf(String(match.groups?.['reason']));
    const reason = UNTELLING_REASON.test(stated)
      ? (markedCause(log.slice(0, match.index))?.trim() ?? stated)
      : stated;
    return {
      identity: `${RULE_NOT_RUN}:ruleset:${name}`,
      message: `PMD did not load the ruleset ${name}, so none of its rules ran: ${reason}`,
    };
  });
}

export function pmdRulesNotRun(log: string): CrashNote[] {
  const notRun = [...refusedRules(log), ...rejectedRulesets(log)];
  return [...new Map(notRun.map((note) => [note.identity, note])).values()].map(
    ({ identity, message }) => ({
      tool: 'pmd',
      rule: RULE_NOT_RUN,
      path: '.',
      identity,
      message,
      classification: 'descriptive',
    }),
  );
}

export function pmdLogRulesNotRun(reportRoot: string): CrashNote[] {
  return pmdRulesNotRun(pmdLog(reportRoot));
}
