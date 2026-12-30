import { validationBehavior } from '../../../libraries/project-libraries.mts';
import { perPolicy } from '../../../head-policy.mts';
import type { EngineRule } from '../typed/rule-facts.mts';
import { knownSelectors, syntaxBanFacts } from './syntax-ban-facts.mts';
import { uiFrameworkFacts } from './ui-framework-facts.mts';

const validationName = perPolicy((policy) => validationBehavior(policy.libraries).name);

function optionFlag(options: readonly unknown[], name: string): string {
  return String(Reflect.get(Object(options[0]), name) === true);
}

export function jsdocFacts(options: readonly unknown[]): Record<string, string> {
  return { jsdoc: optionFlag(options, 'jsdoc') };
}

function commentFacts(options: readonly unknown[]): Record<string, string> {
  return {
    'jsdoc-types': optionFlag(options, 'jsdocTypes'),
    'suppressions-only': optionFlag(options, 'suppressionsOnly'),
    validation: validationName(),
  };
}

function mainFolderFacts(options: readonly unknown[]): Record<string, string> {
  return {
    'source-roots': JSON.stringify(Reflect.get(Object(options[0]), 'sourceRoots') ?? null),
    react: optionFlag(options, 'react'),
  };
}

const SYNTAX_BAN: EngineRule = { settings: syntaxBanFacts, supports: knownSelectors };

export const MODULE_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-comments', { settings: commentFacts }],
  ['file-name-casing', { asks: true }],
  ['no-generic-name', {}],
  ['no-dev-dependency-in-production', { asks: true }],
  ['no-tri-state-boolean', { settings: jsdocFacts }],
  ['no-compatibility-shim', { settings: jsdocFacts }],
  ['no-singular-and-plural-prop', {}],
  ['no-handwritten-boundary-guard', { asks: true, settings: jsdocFacts }],
  ['no-unvalidated-schema-field', {}],
  ['no-module-level-mutable-state', { asks: true }],
  ['no-repeated-string-literal', {}],
  ['no-undefined-only-env-check', { asks: true }],
  ['no-unknown-main-folder', { settings: mainFolderFacts }],
  ['no-single-folder-config-lookup', {}],
  ['no-falsy-error-check', {}],
  ['no-dropped-log-arguments', { asks: true }],
  ['no-interpolated-log-message', { asks: true }],
  ['no-unsafe-path-join', {}],
  ['no-shell-string-command', {}],
  ['no-promise-chain', SYNTAX_BAN],
  ['no-default-export', SYNTAX_BAN],
  ['no-null', SYNTAX_BAN],
  ['no-placeholder-implementation', { asks: true }],
  ['no-hand-quoted-generated-code', {}],
  ['no-aggregate-package-for-one-member', {}],
  ['no-single-shape-manifest-field', {}],
  ['no-ui-framework-in-domain', { facts: uiFrameworkFacts }],
  ['no-keyword-regex-over-source', {}],
  ['no-unchecked-positional-element', {}],
  ['no-unknown-tree-sitter-field', {}],
  ['require-tree-sitter-error-check', {}],
  ['require-compiler-file-name', {}],
  ['require-moved-tsconfig-type-roots', {}],
  ['require-staged-parent-node-modules', {}],
];
