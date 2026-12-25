import {
  REGEX_PART_DEFECT,
  REGEX_BACKTRACKING,
} from '../../catalog/rules/ids/runtime-rule-ids.mts';
import { RULES_TOOL } from '../../catalog/rules/rules-tool.mts';
import {
  REGEX_DIALECTS,
  patternDefects,
} from '../../../../core/tooling/regex-patterns/pattern-defects.mts';
import { textOf } from '../../../../shared/values/readers.mts';
import type { RulesReportEntry } from '../../ingest/typed/ingest-types.mts';
import type { RuleHint } from '../hints/hint-types.mts';

const SITE_RULE = 'regex-pattern';
const RULES: Readonly<Record<string, string>> = {
  part: REGEX_PART_DEFECT,
  backtracking: REGEX_BACKTRACKING,
};

function defectEntries(entry: RulesReportEntry): RulesReportEntry[] {
  const pattern = textOf(entry.data?.['pattern']);
  const flags = textOf(entry.data?.['flags']);
  const found = patternDefects(pattern, {
    flags: flags.replace('a', ''),
    dialect: REGEX_DIALECTS[flags.includes('a') ? 'pythonAscii' : 'python'],
  });
  return ('defects' in found ? found.defects : []).map((defect) => ({
    rule: RULES[defect.kind] ?? '',
    path: entry.path,
    subject: `${defect.rule} ${pattern}`,
    line: entry.line,
    data: { description: defect.description, hint: defect.hint },
  }));
}

export function withRegexDefects(entries: readonly RulesReportEntry[]): RulesReportEntry[] {
  return entries.flatMap((entry) => (entry.rule === SITE_RULE ? defectEntries(entry) : [entry]));
}

const REFERENCE_DATA = {
  [REGEX_PART_DEFECT]: {
    description:
      'A part of this `re` pattern never changes what it matches, does not do what it looks like, or has a shorter form with the same meaning',
    hint: 'Remove the part, rewrite the pattern to match what was meant, or write the shorter form.',
  },
  [REGEX_BACKTRACKING]: {
    description:
      'This `re` pattern has nested or overlapping quantifiers that backtrack super-linearly on some inputs',
    hint: 'Rewrite the pattern without nested or overlapping quantifiers, or use a string method. An exception fits only when the input is bounded and trusted.',
  },
};

export const REGEX_DEFECT_HINTS: readonly RuleHint[] = Object.entries(REFERENCE_DATA).map(
  ([rule, referenceData]) => ({
    tool: RULES_TOOL,
    rules: [rule],
    describe: (_subject, _libraries, data) => String(data['description']),
    referenceData,
    allowedFor: (data) => String(data['hint']),
  }),
);
