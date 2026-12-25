export function textUntilClosed(
  text: string,
  from: number,
  { brackets, open }: { readonly brackets: '()' | '{}'; readonly open: number },
): string | undefined {
  let depth = open;
  for (let index = from; index < text.length; index += 1) {
    const at = brackets.indexOf(text.charAt(index));
    if (at !== -1) {
      depth += at === 0 ? 1 : -1;
      if (depth === 0) {
        return text.slice(from, index);
      }
    }
  }
  return undefined;
}
