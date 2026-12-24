const CHARACTER_CLASS = /\[(?<negated>[!^]?)(?<set>\]?[^\]]*)\]/gu;
const RANGE_OR_LETTER = /.-.|./gsu;
const RANGE_LENGTH = 3;
const MATCHES_NOTHING = '\n';

function contains(set: string, letter: string): boolean {
  return [...set.matchAll(RANGE_OR_LETTER)].some(([part]) => {
    const letters = [...part];
    return letters.length === RANGE_LENGTH
      ? letter >= String(letters[0]) && letter <= String(letters[RANGE_LENGTH - 1])
      : letter === part;
  });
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
