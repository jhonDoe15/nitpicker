const RANGE = /^(?<low>\d+)\.\.(?<high>\d+)$/u;
const WHOLE_NUMBER = /^[ \t\r\n]*(?<digits>\d{1,10})[ \t\r\n]*$/u;
const PUNCTUATION = String.raw`\\[^A-Za-z0-9\s\x80-\u{10FFFF}]`;
const CLASS = String.raw`\[\^?(?:a-z|A-Z|0-9|[\w $.,:/]|\\[dws]|${PUNCTUATION})+\]`;
const QUOTE = String.raw`\\Q[^\\]+\\E`;
const SINGLE = new RegExp(`${QUOTE}|${PUNCTUATION}|${CLASS}`, 'gu');
const COUNT = String.raw`\{(?:\d{1,3},?|[01],[1-9]\d{0,2})\}`;
const QUANTIFIED = String.raw`(?:[\w /:@,~%=<>!'"#;.-]|\\[dDwWsS])(?:(?:[*+?]|${COUNT})[+?]?)?`;
const SEQUENCE = String.raw`(?:${QUANTIFIED}|\\b|[|^$])*`;
const GROUP = new RegExp(String.raw`\((?:\?:)?${SEQUENCE}\)`, 'gu');
const WHOLE = new RegExp(`^${SEQUENCE}$`, 'u');
const ATOM = 'x';
const LONGEST_PATTERN = 1000;
const DEEPEST_GROUP = 10;

/** Whether Java surely compiles the pattern: a small part of its syntax that has no invalid form. */
export function isSurePattern(pattern: string): boolean {
  const flat = Array.from({ length: DEEPEST_GROUP }).reduce<string>(
    (text) => text.replaceAll(GROUP, ATOM),
    pattern.replaceAll(SINGLE, ATOM),
  );
  return pattern.length <= LONGEST_PATTERN && WHOLE.test(flat);
}

function isInRange(value: string, low: string, high: string | undefined): boolean {
  const digits = WHOLE_NUMBER.exec(value)?.groups?.['digits'];
  return digits !== undefined && Number(digits) >= Number(low) && Number(digits) <= Number(high);
}

/** Whether PMD surely accepts the value for a property of that kind (see `propertyTable`). */
export function isSureValue(kind: string, value: string): boolean {
  if (value.trim() === '') {
    return false;
  }
  if (kind === 'any') {
    return true;
  }
  if (kind === 'pattern') {
    return isSurePattern(value);
  }
  const { low, high } = RANGE.exec(kind)?.groups ?? {};
  return low === undefined ? kind.split('|').includes(value) : isInRange(value, low, high);
}
