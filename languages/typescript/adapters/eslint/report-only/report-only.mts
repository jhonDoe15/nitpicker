import { carriesUpgradeNote } from '../../../preset/dependency-versions/upgrade-note.mts';

const REPORT_ONLY_RULES = new Set([
  'nitpicker/no-presence-truthiness',
  'nitpicker/no-empty-every-signal',
  'nitpicker/promise-wait-deadline',
  'nitpicker/no-check-then-write',
  'nitpicker/no-sequential-independent-reads',
  'nitpicker/no-early-wait-on-started-work',
  'nitpicker/react-no-hydration-mismatch',
  'nitpicker/no-full-list-for-early-answer',
  'nitpicker/no-key-list-lookup',
  'nitpicker/no-full-split-for-first-part',
]);

const LONG_DOC_COMMENT = /^This doc comment's description is \d+ lines \(limit \d+\)\./u;

export function isReportOnly(ruleId: string, message: string): boolean {
  return (
    REPORT_ONLY_RULES.has(ruleId) ||
    carriesUpgradeNote(ruleId, message) ||
    (ruleId === 'nitpicker/no-comments' && LONG_DOC_COMMENT.test(message))
  );
}
