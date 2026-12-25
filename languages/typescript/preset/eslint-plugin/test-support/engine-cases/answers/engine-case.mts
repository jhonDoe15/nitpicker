import type { Linter, RuleTester } from 'eslint';
import {
  fieldOf,
  fieldsOf,
  listOf,
  optionalText,
  textOf,
  type Fields,
} from '../../../../../../../shared/values/readers.mts';

export type RuleTests = Parameters<RuleTester['run']>[2];

export type EngineCase = {
  readonly code: string;
  readonly filename: string | undefined;
  readonly options: readonly unknown[];
  readonly parserOptions: Fields;
  readonly globals: Readonly<Record<string, string>>;
  readonly extension: string;
  readonly policy: Fields;
};

function merged(config: Linter.Config, test: unknown, key: string): Fields {
  return {
    ...fieldsOf(fieldOf(config.languageOptions, key)),
    ...fieldsOf(fieldOf(fieldOf(test, 'languageOptions'), key)),
  };
}

function extensionOf(config: Linter.Config, test: unknown, parserOptions: Fields): string {
  const parser =
    fieldOf(fieldOf(test, 'languageOptions'), 'parser') ??
    fieldOf(config.languageOptions, 'parser');
  const language = parser === undefined ? 'js' : 'ts';
  return fieldOf(parserOptions['ecmaFeatures'], 'jsx') === true ? `${language}x` : language;
}

function caseOf(config: Linter.Config, test: unknown): EngineCase {
  const written = typeof test === 'string' ? { code: test } : test;
  const parserOptions = merged(config, written, 'parserOptions');
  const globals = Object.entries(merged(config, written, 'globals'));
  return {
    code: textOf(fieldOf(written, 'code')),
    filename: optionalText(fieldOf(written, 'filename')),
    options: listOf(fieldOf(written, 'options')),
    parserOptions,
    globals: Object.fromEntries(globals.map(([name, access]) => [name, String(access)])),
    extension: extensionOf(config, written, parserOptions),
    policy: fieldsOf(fieldOf(fieldOf(written, 'settings'), 'nitpickerTestTimeoutPolicy')),
  };
}

export function engineCases(config: Linter.Config, { valid, invalid }: RuleTests): EngineCase[] {
  return [...valid, ...invalid].map((test) => caseOf(config, test));
}
