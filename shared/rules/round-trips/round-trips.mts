import { reachableFrom } from '../../lists/lists.mts';

export function isTestedPair(
  tests: readonly ReadonlySet<string>[],
  {
    earlier,
    later,
  }: { readonly earlier: { readonly name: string }; readonly later: { readonly name: string } },
): boolean {
  return tests.some((names) => names.has(earlier.name) && names.has(later.name));
}

export function roundTripMessage({
  first,
  second,
  example,
}: {
  first: string;
  second: string;
  example: string;
}): string {
  return `${first} and ${second} turn values into each other, and no test runs one on the output of the other, so a field that one of them drops or garbles goes unnoticed. Add a test that calls both on the same value: ${example}, with values that need escaping or mapping (quotes, newlines, non-ASCII, empty and absent fields).`;
}

export function reachableNames(
  names: Iterable<string>,
  helpers: ReadonlyMap<string, Iterable<string>>,
): Set<string> {
  return reachableFrom(names, (name) => helpers.get(name) ?? []);
}

export function shownMember(owner: string | undefined, member: { readonly name: string }): string {
  return owner === undefined ? member.name : `${owner}.${member.name}`;
}

export function memberCall(
  owner: string | undefined,
  member: { readonly name: string; readonly isStatic: boolean },
  argument: string,
): string {
  return owner === undefined || member.isStatic
    ? `${shownMember(owner, member)}(${argument})`
    : `${argument}.${member.name}()`;
}
