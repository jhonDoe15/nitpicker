import { FILE_LIMIT_DEFAULTS } from '../../../shared/project-rules/size-rules.mts';
import {
  JAVA_FORMATTER,
  JAVA_FORMATTER_MIN_SHARE,
  JAVA_FORMATTER_MIN_VOTES,
  JAVA_LINE_LENGTH_ID,
} from '../catalog/conventions/java-conventions.mts';

type Choice = { choice: string; from: string };

const UNCLEAR = 'the Java files: no formatter is declared and the vote is not clear';
const SHARE = `${String(JAVA_FORMATTER_MIN_SHARE * 100)}%`;
const NEEDED = `a formatter needs ${SHARE} of at least ${String(JAVA_FORMATTER_MIN_VOTES)}`;
const PIN_FORMATTER = `pin "conventions.${JAVA_FORMATTER}" to "google" or "palantir" to check one`;
const PIN_WIDTH = `pin "conventions.${JAVA_LINE_LENGTH_ID}" to change it`;

function tallyOf(counts: Readonly<Record<string, number>>): string {
  const ranked = Object.entries(counts)
    .filter(([, count]) => count > 0)
    .sort(([, left], [, right]) => right - left);
  const votes = ranked.reduce((total, [, count]) => total + count, 0);
  const named = ranked.map(([option, count]) => `${option} ${String(count)}`).join(', ');
  return votes === 0 ? 'no file votes' : `${named} of ${String(votes)} voting files`;
}

function unusedPins(pins: readonly string[]): string {
  const named = pins.map((id) => `"conventions.${id}"`).join(' and ');
  const verb = pins.length === 1 ? 'applies' : 'apply';
  return pins.length === 0 ? '' : `; ${named} ${verb} only once a formatter runs`;
}

/**
 * No Java formatter, when no build file declares one and the files give no decisive vote: the tally, how
 * to pin one, and any formatter version or options pin that therefore does nothing.
 */
export function unclearFormatterVote(
  counts: Readonly<Record<string, number>>,
  pins: readonly string[] = [],
): Choice {
  return {
    choice: 'none',
    from: `${UNCLEAR} (${tallyOf(counts)}; ${NEEDED}); ${PIN_FORMATTER}${unusedPins(pins)}`,
  };
}

/**
 * The Java width with no formatter and no measured width: 100 columns is only google-java-format's, so it is
 * the limit of the other presets.
 */
function widthWithoutFormatter(files: number): Choice {
  return {
    choice: String(FILE_LIMIT_DEFAULTS.lineLength),
    from: `nitpicker's default with no formatter: no clear width in ${String(files)} measured files; ${PIN_WIDTH}`,
  };
}

/**
 * A formatter that only the files' vote chose: how many sampled files voted at all, and that the run drops its
 * check when most checked files fail it.
 */
export function votedFormatterNote({
  counts,
  files,
}: {
  counts: Readonly<Record<string, number>>;
  files: number;
}): string {
  const votes = Object.values(counts).reduce((total, count) => total + count, 0);
  return `of ${String(files)} sampled Java files, ${String(votes)} had wrapped code to vote on; its format check is dropped if most files fail it`;
}

export function noFormatterWidth(
  width: { source: string | undefined; files: number } | undefined,
): Record<string, Choice> {
  return width?.source === 'default' && width.files > 0
    ? { [JAVA_LINE_LENGTH_ID]: widthWithoutFormatter(width.files) }
    : {};
}
