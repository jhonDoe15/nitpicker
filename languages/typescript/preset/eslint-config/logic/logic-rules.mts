import type { Linter } from 'eslint';
import { type ParserOptions, linterConfigs } from '../typed/config-types.mts';
import { tseslint } from '../registry/policy-plugins.mts';
import { nitpickerRules } from '../../eslint-plugin/index.mts';

const SYNTAX_RULES = {
  'array-callback-return': ['error', { allowImplicit: false, checkForEach: false }],
  'no-unreachable-loop': 'error',
  'no-unmodified-loop-condition': 'error',
  'no-template-curly-in-string': 'error',
  'no-constructor-return': 'error',
  'no-useless-return': 'error',
  '@typescript-eslint/no-unused-private-class-members': 'error',
  'no-useless-concat': 'error',
  'no-useless-call': 'error',
};

const OWN_RULES = {
  'nitpicker/no-operand-slip': 'error',
};

const TYPED_RULES = {
  '@typescript-eslint/require-array-sort-compare': ['error', { ignoreStringArrays: true }],
};

const OWN_TYPED_RULES = {
  'nitpicker/no-decided-condition': 'error',
};

export function logicConfigFor(
  files: string[],
  parserOptions: ParserOptions | undefined,
): Linter.Config[] {
  const plugins = { '@typescript-eslint': tseslint.plugin };
  return linterConfigs([
    { files, languageOptions: { parser: tseslint.parser }, plugins, rules: SYNTAX_RULES },
    {
      files,
      languageOptions: { parser: tseslint.parser },
      plugins: { nitpicker: nitpickerRules },
      rules: OWN_RULES,
    },
    {
      files,
      languageOptions: { parser: tseslint.parser, parserOptions },
      plugins,
      rules: TYPED_RULES,
    },
    {
      files,
      languageOptions: { parser: tseslint.parser, parserOptions },
      plugins: { nitpicker: nitpickerRules },
      rules: OWN_TYPED_RULES,
    },
  ]);
}
