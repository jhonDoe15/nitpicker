const COMMENT = String.raw`/\*(?:[^*]|\*(?!/))*\*/|//[^\n]*\n`;
const TRIVIA = String.raw`(?:\s|\(|\?\.|${COMMENT})*`;
const SPECIFIER = String.raw`${TRIVIA}(["'\x60])((?:\\.|(?!\1)[^\\\n])*)\1`;
const LOADED_TEXT = new RegExp(String.raw`\b(?:from|import|require)(?=${SPECIFIER})`, 'gu');
const CALLED_TEXT = new RegExp(String.raw`\bimport(?=(?:\s|${COMMENT})*\(${SPECIFIER})`, 'gu');
const LOADS_WITH_TYPE_ARGUMENTS = /\brequire\s*(?:\?\.\s*)?</u;

function specifiersAfter(keyword: RegExp, text: string): ReadonlySet<string> | undefined {
  const specifiers = new Set<string>();
  for (const [, , specifier = ''] of text.matchAll(keyword)) {
    if (specifier.includes('\\')) {
      return undefined;
    }
    specifiers.add(specifier);
  }
  return specifiers;
}

/** Every module name the text may load, or undefined when only a parser can tell. */
export function writtenSpecifiers(text: string): ReadonlySet<string> | undefined {
  return LOADS_WITH_TYPE_ARGUMENTS.test(text) ? undefined : specifiersAfter(LOADED_TEXT, text);
}

/** Every module name an `import()` in the text may load, or undefined when only a parser can tell. */
export function calledSpecifiers(text: string): ReadonlySet<string> | undefined {
  return specifiersAfter(CALLED_TEXT, text);
}
