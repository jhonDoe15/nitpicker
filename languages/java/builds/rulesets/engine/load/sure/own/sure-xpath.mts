const LITERAL_PATTERN_PARTS = [
  String.raw`\\[.dDwWsS$()[\]{}*+?|\\^-]`,
  String.raw`\[\^?(?:a-z|A-Z|0-9|[\w $.,:/])+\]`,
  String.raw`[\w :/@,=<>!"'#;.-]`,
];
const PIECE = `(?:${LITERAL_PATTERN_PARTS.join('|')})[*+?]?`;
const PIECES = String.raw`(?:${PIECE}|\|)*`;
const XPATH_PATTERN = new RegExp(
  String.raw`^\^?(?:${PIECE}|\|(?=.)|\(${PIECES}\)[*+?]?)*\$?$`,
  'u',
);

const BLANK = String.raw`[ \t\r\n]*`;
const AXIS = [
  '(?:ancestor|descendant)(?:-or-self)?::',
  '(?:child|parent|self)::',
  '(?:following|preceding)(?:-sibling)?::',
].join('|');
const NAME_END = String.raw`(?![\w.:-])`;
const TYPE_TEST = String.raw`pmd-java:(?:typeIs|typeIsExactly|hasAnnotation)\(${BLANK}(?:'[\w.$]+'|"[\w.$]+")${BLANK}\)`;

/** Each token of a query with the letter that stands for it in the grammar below. */
const TOKENS: readonly (readonly [RegExp, string])[] = [
  [/[ \t\r\n]+/uy, ''],
  [/\(:(?:(?!\(:|:\))[^])*:\)/uy, ''],
  [new RegExp(TYPE_TEST, 'uy'), 'b'],
  [/pmd-java:modifiers\([ \t\r\n]*\)/uy, 'M'],
  [/(?:true|false)\([ \t\r\n]*\)/uy, 'b'],
  [/(?:position|last)\([ \t\r\n]*\)/uy, 'p'],
  [/(?:and|or)(?![\w.:-])/uy, '&'],
  [/not(?=[ \t\r\n]*\()/uy, '!'],
  [/count(?=[ \t\r\n]*\()/uy, 'c'],
  [/string-length(?=[ \t\r\n]*\()/uy, 'l'],
  [/(?:upper|lower)-case(?=[ \t\r\n]*\()/uy, 'u'],
  [/(?:exists|empty)(?=[ \t\r\n]*\()/uy, 'e'],
  [/(?:starts-with|ends-with|contains)(?=[ \t\r\n]*\()/uy, 'f'],
  [/matches(?=[ \t\r\n]*\()/uy, 'm'],
  [new RegExp(String.raw`(?:[A-Z][A-Za-z]*${NAME_END}|\*)`, 'uy'), 'n'],
  [new RegExp(String.raw`(?:${AXIS})(?:[A-Z][A-Za-z]*${NAME_END}|\*|node\(\))`, 'uy'), 'o'],
  [new RegExp(`@[A-Z][A-Za-z]*${NAME_END}`, 'uy'), 'a'],
  [/\.\.?(?![\w.])/uy, 'o'],
  [/\/\//uy, 'D'],
  [/\//uy, '/'],
  [/!=|<=|>=|[=<>]/uy, '='],
  [/\d{1,9}(?![\w.])/uy, '0'],
  [/[[\]()|,]/uy, '$&'],
];
const STRING = /(?<quote>['"])(?<text>(?:(?!\k<quote>)[^])*)\k<quote>(?!\k<quote>)/uy;
const VARIABLE = /\$(?<variable>[A-Za-z]\w*)(?![\w.:-])/uy;
/** The letter of each property a query may name: `s` for a text, `0` for a number, `b` for a switch. */
export type Variables = ReadonlyMap<string, string>;

const LONGEST_QUERY = 5000;
const MOST_LETTERS = 500;
const DEEPEST_QUERY = 30;
const UNSURE = '?';

const STEPS = '(?:/[nog]x*|Dnx*){0,9}';
const PATH = `(?:[nog]x*${STEPS})`;
const NODES = String.raw`${PATH}(?:\|${PATH})*`;
const ATTRIBUTE = `(?:(?:${PATH}[/D])?a)`;
const RESULT = `(?:[/D]nx*${STEPS}|${PATH})`;
const TEXT = '[sr]';
const COMPARED = [
  `${ATTRIBUTE}=(?:${ATTRIBUTE}|${TEXT}|[tq0b])`,
  `t=(?:${ATTRIBUTE}|${TEXT}|[tq])`,
  `0=(?:${ATTRIBUTE}|0)`,
  'b=b',
  'p=[0p]',
  `M=(?:${TEXT}|q)`,
].join('|');
const TERM = `(?:${COMPARED}|b|${ATTRIBUTE}|${NODES})`;
const TRUTH = `${TERM}(?:&${TERM})*`;

function whole(source: string): RegExp {
  return new RegExp(`^(?:${source})$`, 'u');
}

const TRUTHS = whole(TRUTH);
/** What stands between brackets, by the letter before them, with the letter for the whole. */
const GROUPS: Readonly<Record<string, readonly (readonly [RegExp, string])[]>> = {
  '': [
    [whole(NODES), 'g'],
    [whole(`${TEXT}(?:,${TEXT})*`), 'q'],
    [TRUTHS, 'b'],
  ],
  '!': [[TRUTHS, 'b']],
  c: [[whole(NODES), '0']],
  e: [[whole(NODES), 'b']],
  l: [[whole(ATTRIBUTE), '0']],
  u: [[whole(ATTRIBUTE), 't']],
  f: [[whole(`${ATTRIBUTE},${TEXT}`), 'b']],
  m: [[whole(`${ATTRIBUTE},r`), 'b']],
};
const PREDICATE = whole(`0|p|${TRUTH}`);
const INNERMOST = /(?<named>[!celfmu]?)\((?<inside>[^()[\]]*)\)|\[(?<predicate>[^()[\]]*)\]/gu;
const QUERY = whole(String.raw`${RESULT}(?:\|${RESULT})*`);

function groupAt(token: RegExp, query: string, at: number, group: string): string | undefined {
  token.lastIndex = at;
  return token.exec(query)?.groups?.[group];
}

function valueLetter(query: string, at: number, variables: Variables): [string, number] {
  const text = groupAt(STRING, query, at, 'text');
  if (text !== undefined) {
    return [XPATH_PATTERN.test(text) ? 'r' : 's', STRING.lastIndex];
  }
  const name = groupAt(VARIABLE, query, at, 'variable');
  const letter = name === undefined ? undefined : variables.get(name);
  return letter === undefined ? [UNSURE, query.length] : [letter, VARIABLE.lastIndex];
}

function letterAt(query: string, at: number, variables: Variables): [string, number] {
  for (const [token, letter] of TOKENS) {
    token.lastIndex = at;
    const found = token.exec(query)?.[0];
    if (found !== undefined) {
      return [letter === '$&' ? found : letter, token.lastIndex];
    }
  }
  return valueLetter(query, at, variables);
}

function lettersOf(query: string, variables: Variables): string {
  let letters = '';
  let at = 0;
  while (at < query.length) {
    const [letter, end] = letterAt(query, at, variables);
    letters += letter;
    at = end;
  }
  return letters;
}

function reduced(letters: string): string {
  return letters.replaceAll(INNERMOST, (_, named: string, inside: string, predicate?: string) => {
    if (predicate !== undefined) {
      return PREDICATE.test(predicate) ? 'x' : UNSURE;
    }
    return GROUPS[named]?.find(([form]) => form.test(inside))?.[1] ?? UNSURE;
  });
}

/**
 * Whether PMD surely compiles the query: a small part of XPath with no invalid form, whose variables
 * are the properties given. PMD's XPath engine fails on some odd paths with a valid form, such as `//.`
 * or a `/` inside brackets, takes exponential time on long paths and overflows its stack on long
 * queries, so those are left out too.
 */
export function isSureXPath(query: string, variables: Variables): boolean {
  if (query.length > LONGEST_QUERY) {
    return false;
  }
  const letters = lettersOf(query, variables);
  return (
    letters.length <= MOST_LETTERS &&
    QUERY.test(Array.from({ length: DEEPEST_QUERY }).reduce<string>(reduced, letters))
  );
}
