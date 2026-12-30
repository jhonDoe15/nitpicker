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

/** The same options for oxfmt, all of them written out so that no `.editorconfig` fills one in. */
export function oxfmtConfig(prettierConfig: string): string | undefined {
  const options = fieldsOf(parseJson(prettierConfig));
  return Object.keys(options).every((name) => Object.hasOwn(PRETTIER_DEFAULTS, name))
    ? JSON.stringify({ ...PRETTIER_DEFAULTS, ...options })
    : undefined;
}

/** The line width of a config that `oxfmtConfig` accepts. */
export function printWidthOf(prettierConfig: string): number {
  const { printWidth } = fieldsOf(parseJson(prettierConfig));
  return typeof printWidth === 'number' ? printWidth : PRETTIER_DEFAULTS.printWidth;
}

const JSON_LAYOUT = ['bracketSpacing', 'endOfLine', 'objectWrap', 'tabWidth', 'useTabs'] as const;

/** Whether the options that change the layout of JSON, other than its width, are the defaults. */
export function hasPlainJsonLayout(prettierConfig: string): boolean {
  const options = { ...PRETTIER_DEFAULTS, ...fieldsOf(parseJson(prettierConfig)) };
  return JSON_LAYOUT.every((name) => options[name] === PRETTIER_DEFAULTS[name]);
}
