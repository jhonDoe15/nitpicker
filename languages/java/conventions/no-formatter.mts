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

/**
 * No Java formatter, when no build file declares one and the files give no decisive vote: the tally and how
 * to pin one.
 */
export function unclearFormatterVote(counts: Readonly<Record<string, number>>): Choice {
  return { choice: 'none', from: `${UNCLEAR} (${tallyOf(counts)}; ${NEEDED}); ${PIN_FORMATTER}` };
}

/**
 * The Java width with no formatter and no measured width: 100 columns is only google-java-format's, so it is
 * the limit of the other presets.
 */
export function widthWithoutFormatter(files: number): Choice {
  return {
    choice: String(FILE_LIMIT_DEFAULTS.lineLength),
    from: `nitpicker's default with no formatter: no clear width in ${String(files)} measured files; ${PIN_WIDTH}`,
  };
}
