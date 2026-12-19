import { checkoutModuleUrl } from '../../../../../shared/paths/checkout-module.mts';
import { type LazySource, pickField, pickHolder } from './lazy-loading.mts';

type PackageEntry = { readonly field?: string };

/** The ESLint plugin packages the lint policy uses, by registry key: the package and, for a package that holds
 * more than the plugin, the field the plugin is in. */
export const PLUGIN_PACKAGES: Readonly<Record<string, PackageEntry>> = {
  'typescript-eslint': { field: 'plugin' },
  '@vitest/eslint-plugin': {},
  'eslint-plugin-cypress': {},
  'eslint-plugin-formatjs': {},
  'eslint-plugin-functional': {},
  'eslint-plugin-jest': {},
  'eslint-plugin-jsx-a11y-x': {},
  'eslint-plugin-playwright': {},
  'eslint-plugin-react-dom': {},
  'eslint-plugin-react-hooks': {},
  'eslint-plugin-react-web-api': {},
  'eslint-plugin-react-x': {},
  'eslint-plugin-regexp': {},
  'eslint-plugin-testing-library': {},
};

/** The parsers the lint policy uses, by registry key: the package and the field the parser is in. */
export const PARSER_PACKAGES: Readonly<Record<string, PackageEntry>> = {
  'typescript-eslint': { field: 'parser' },
};

/** The registry key of nitpicker's own plugin, whose rules each live in a module of their own. */
export const NITPICKER = 'nitpicker';

const PLUGIN_FOLDER = new URL('../../eslint-plugin/', import.meta.url);

function packageSource(key: string, entry: PackageEntry | undefined, holds: string): LazySource {
  const field = entry?.field;
  return {
    url: import.meta.resolve(key),
    pick: (module) => (field === undefined ? pickHolder(module, holds) : pickField(module, field)),
  };
}

export function pluginSource(key: string): LazySource {
  return packageSource(key, PLUGIN_PACKAGES[key], 'rules');
}

export function parserSource(key: string): LazySource {
  return packageSource(key, PARSER_PACKAGES[key], 'parseForESLint');
}

/** A nitpicker rule's module, from its path in the plugin folder as the packaged build has it (`.mjs`). */
export function nitpickerRuleSource(file: string): LazySource {
  return {
    url: checkoutModuleUrl(new URL(file, PLUGIN_FOLDER)).href,
    pick: (module) => pickField(module, 'rule'),
  };
}
