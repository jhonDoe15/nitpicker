import { fieldsOf, parseJson } from '../../../../../shared/values/readers.mts';

const PRETTIER_DEFAULTS = {
  arrowParens: 'always',
  bracketSameLine: false,
  bracketSpacing: true,
  embeddedLanguageFormatting: 'auto',
  endOfLine: 'lf',
  jsxSingleQuote: false,
  objectWrap: 'preserve',
  printWidth: 80,
  quoteProps: 'as-needed',
  semi: true,
  singleAttributePerLine: false,
  singleQuote: false,
  tabWidth: 2,
  trailingComma: 'all',
  useTabs: false,
};

/** All options of a config, written out; nothing when it has one that is not listed above. */
export function fullOptions(prettierConfig: string): string | undefined {
  const options = fieldsOf(parseJson(prettierConfig));
  return Object.keys(options).every((name) => Object.hasOwn(PRETTIER_DEFAULTS, name))
    ? JSON.stringify({ ...PRETTIER_DEFAULTS, ...options })
    : undefined;
}
