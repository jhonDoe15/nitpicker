import { RUST_RULES_TOOL } from '../../../catalog/rust-config.mts';
import { isCertain } from '../certain-results/certain-results.mts';
import type { FindingRow } from '../../rust-types.mts';

const SILENT_DROP = 'no-silent-error-drop';
const QUIET_DROP = '_QuietErrorDrop';
const LET_UNDERSCORE = 'let_underscore_must_use';

function placeOf({ path, location }: FindingRow): string {
  return `${path}:${String(location?.line)}`;
}

/**
 * Each dropped error once: clippy's `let _ =` lint stays only where the engine neither reports the
 * place nor knows that nothing is lost there. The engine's marks are no findings.
 */
export function droppedErrorsOnce(
  built: readonly FindingRow[],
  found: readonly FindingRow[],
): FindingRow[] {
  const judged = new Set(
    found
      .filter(
        ({ tool, rule }) =>
          tool === RUST_RULES_TOOL && (rule === SILENT_DROP || rule === QUIET_DROP),
      )
      .map(placeOf),
  );
  return [
    ...built.filter((finding) => finding.rule !== LET_UNDERSCORE || !judged.has(placeOf(finding))),
    ...found.filter(({ rule }) => rule !== QUIET_DROP && !isCertain(rule)),
  ];
}
