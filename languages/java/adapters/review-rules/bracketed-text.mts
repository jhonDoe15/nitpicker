const BRACKETS = { '()': /[()]/gu, '{}': /[{}]/gu };

export function textUntilClosed(
  text: string,
  from: number,
  { brackets, open }: { readonly brackets: keyof typeof BRACKETS; readonly open: number },
): string | undefined {
  let depth = open;
  const rest = text.slice(from);
  for (const { 0: bracket, index } of rest.matchAll(BRACKETS[brackets])) {
    depth += brackets.startsWith(bracket) ? 1 : -1;
    if (depth === 0) {
      return rest.slice(0, index);
    }
  }
  return undefined;
}
