export const LABEL = 'status: fixed-on-integration';
const KEYWORD = String.raw`(?<!\bnot )\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?):?[ \t]+`;
const LIST = String.raw`#\d+(?:[ \t,]+(?:and[ \t]+)?#\d+)*`;
const KEYWORD_LIST = new RegExp(`${KEYWORD}(${LIST})`, 'giu');
const FENCE = /^[ \t]*(?:```|~~~)/u;
const QUOTE = /^[ \t]*>/u;
const ISSUE_REFERENCE = /#(\d+)/gu;
export const COMMENT_PREFIX = 'Fixed on `integration` by #';
const COMMENT_REFERENCE = /^Fixed on `integration` by #(\d+)\b/gmu;
const DAY_MS = 24 * 60 * 60 * 1000;
const WINDOW_SLACK_DAYS = 3;
const FALLBACK_WINDOW_DAYS = 30;

function proseLines(text: string): string {
  const kept: string[] = [];
  let fenced = false;
  for (const line of text.split('\n')) {
    if (FENCE.test(line)) {
      fenced = !fenced;
    } else if (!(fenced || QUOTE.test(line))) {
      kept.push(line);
    }
  }
  return kept.join('\n');
}

function referencedNumbers(text: string, pattern: RegExp): number[] {
  const found = new Set<number>();
  for (const match of text.matchAll(pattern)) {
    found.add(Number(match[1]));
  }
  return [...found];
}

function sortedNumbers(found: Iterable<number>): number[] {
  return [...new Set(found)].sort((a, b) => a - b);
}

export function closingReferences(text: string): number[] {
  const lists = proseLines(text).matchAll(KEYWORD_LIST);
  return sortedNumbers(
    [...lists].flatMap((match) => referencedNumbers(match.slice(1).join(''), ISSUE_REFERENCE)),
  );
}

export function fixedComment(pullRequest: number): string {
  return `${COMMENT_PREFIX}${String(pullRequest)}. It closes when \`integration\` merges into \`main\`.`;
}

export function fixingPullRequests(comments: readonly string[]): number[] {
  return sortedNumbers(
    comments.flatMap((comment) => referencedNumbers(comment, COMMENT_REFERENCE)),
  );
}

export function windowStart(mainMergeOpenTimes: readonly string[], now: Date): string {
  const times = mainMergeOpenTimes
    .map((time) => Date.parse(time))
    .filter((time) => !Number.isNaN(time));
  const latest = times.reduce(
    (left, right) => (right > left ? right : left),
    Number.NEGATIVE_INFINITY,
  );
  const start =
    times.length === 0
      ? now.getTime() - FALLBACK_WINDOW_DAYS * DAY_MS
      : latest - WINDOW_SLACK_DAYS * DAY_MS;
  return new Date(start).toISOString().slice(0, 10);
}
