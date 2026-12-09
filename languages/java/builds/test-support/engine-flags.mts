/** The value an engine call gives a flag, or undefined when the call does not name the flag. */
export function flagValue(
  argumentList: readonly string[] | undefined,
  flag: string,
): string | undefined {
  const list = argumentList ?? [];
  const at = list.indexOf(flag);
  return at === -1 ? undefined : list[at + 1];
}
