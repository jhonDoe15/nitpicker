const CHARACTER_CLASS = /\[(?<negated>[!^]?)(?<set>\]?[^\]]*)\]/gu;
const RANGE_OR_LETTER = /(?<first>.)(?:-(?<last>.))?/gsu;
const MATCHES_NOTHING = '\n';

function contains(set: string, letter: string): boolean {
  return [...set.matchAll(RANGE_OR_LETTER)].some(
    ([, first, last = first]) => letter >= String(first) && letter <= String(last),
  );
}

export function classExpander(names: readonly string[]): (glob: string) => string {
  const letters = [...new Set(names.join(''))].filter((letter) => letter !== '/');
  return (glob) =>
    glob.replaceAll(CHARACTER_CLASS, (_class, negated: string, set: string) => {
      const matching = letters.filter((letter) => contains(set, letter) === (negated === ''));
      return matching.length === 0
        ? MATCHES_NOTHING
        : `{${matching.map((letter) => `\\${letter}`).join(',')}}`;
    });
}
