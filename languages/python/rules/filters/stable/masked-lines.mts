const SKIPPED =
  /#[^\n]*|('''|""")(?:\\[\s\S]|(?!\1)[^\\])*(?:\1|$)|(['"])(?:\\[\s\S]|(?!\2)[^\\\n])*(?:\2|$)/gmu;

export function maskedLines(lines: readonly string[]): string[] {
  return lines
    .join('\n')
    .replace(SKIPPED, (found) => found.replace(/[^\n]/gu, ' '))
    .split('\n');
}
