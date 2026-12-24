import { RUST_RULES_TOOL } from '../../../catalog/rust-config.mts';
import type { FindingRow } from '../../rust-types.mts';

const DEAD_CODE = 'dead_code';
const UNUSED_PUBLIC_ITEM = 'no-unused-public-item';
const FIELD_WARNING = /^fields? /u;
const UNNAMED_WARNING = /^multiple /u;

function nameOf({ message }: FindingRow): string {
  return message.split('`').slice(1, 2).join('');
}

function covers(dead: FindingRow, unused: FindingRow): boolean {
  if (dead.path !== unused.path || FIELD_WARNING.test(dead.message)) {
    return false;
  }
  return UNNAMED_WARNING.test(dead.message)
    ? dead.location?.line === unused.location?.line
    : dead.message.includes(`\`${nameOf(unused)}\``);
}

/** The findings without the unused public items that rustc already reports as dead code. */
export function withoutDeadCode(
  findings: readonly FindingRow[],
  built: readonly FindingRow[],
): FindingRow[] {
  const dead = built.filter(({ rule }) => rule === DEAD_CODE);
  return findings.filter(
    (finding) =>
      finding.tool !== RUST_RULES_TOOL ||
      finding.rule !== UNUSED_PUBLIC_ITEM ||
      !dead.some((reported) => covers(reported, finding)),
  );
}
