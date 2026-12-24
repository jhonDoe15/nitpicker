import path from 'node:path';
import { isCompositionRootFile } from '../../rules/boundaries/composition/composition-root-files.mts';
import { exceptionHint as untypedExceptionHint } from '../../../../../../shared/hygiene/rules.mts';
import { folderCasing as untypedFolderCasing } from '../../../../conventions/file-name-casing.mts';
import { validationBehavior as untypedValidationBehavior } from '../../../libraries/project-libraries.mts';
import { siblingNames } from '../../rules/naming/file-name-casing.mts';
import {
  isUnpublishedScript,
  nearestManifest,
} from '../../rules/dependencies/package-manifest.mts';
import { isTestSupportFile } from '../../rules/dependencies/support-files.mts';
import { perPolicy, readLayout, type LibraryChoices } from '../../rules/typed/policy-views.mts';
import type { EngineRule, FactProject } from '../typed/rule-facts.mts';
import { fileLibraries } from '../library-facts/project-libraries-fact.mts';
import { knownSelectors, syntaxBanFacts } from './syntax-ban-facts.mts';
import { uiFrameworkFacts } from './ui-framework-facts.mts';
import { isNonProductionPath } from '../../../../../../shared/rules/placeholders/placeholder-comments.mts';
import type { ValidationBehavior } from '../../../libraries/typed/library-types.mts';

const exceptionHint: (rule: string, file: string) => string = untypedExceptionHint;
const folderCasing: (file: string, siblingNames: readonly string[]) => string | undefined =
  untypedFolderCasing;
const validationBehavior: (libraries: LibraryChoices | undefined) => ValidationBehavior =
  untypedValidationBehavior;

const DEV_DEPENDENCY_RULE = 'nitpicker/no-dev-dependency-in-production';
const validationName = perPolicy((policy) => validationBehavior(policy.libraries).name);

function optionFlag(options: readonly unknown[], name: string): string {
  return String(Reflect.get(Object(options[0]), name) === true);
}

function projectPath(root: string, file: string): string {
  return path.relative(root, file).split(path.sep).join('/');
}

function projectFile(root: string, filename: string): string {
  const relative = path.relative(root, filename);
  const inside = relative !== '' && !relative.startsWith('..') && !path.isAbsolute(relative);
  return (inside ? relative : path.basename(filename)).replaceAll('\\', '/');
}

function fileNameCasingFacts(
  filename: string,
  options: readonly unknown[],
  { root }: FactProject,
): Record<string, string> {
  const option: unknown = options[0];
  const casingOption: unknown = Reflect.get(Object(option), 'casing');
  const file = projectFile(root, filename);
  const directory = path.posix.dirname(file);
  const layout = readLayout();
  const siblings = siblingNames(filename).filter(
    (name) => !layout.isGeneratedPath(path.posix.join(directory, name)),
  );
  const folder =
    Reflect.get(Object(option), 'pinned') === true ? undefined : folderCasing(file, siblings);
  return {
    casing: folder ?? (typeof casingOption === 'string' ? casingOption : 'kebab-case'),
    folder: String(folder !== undefined),
    generated: String(layout.isGeneratedPath(file)),
  };
}

function devDependencyFacts(
  filename: string,
  _options: readonly unknown[],
  { root }: FactProject,
): Record<string, string> {
  const file = projectPath(root, filename);
  const manifest = nearestManifest(path.dirname(filename));
  if (manifest === undefined || isTestSupportFile(file)) {
    return {};
  }
  if (manifest.kind === 'unreadable') {
    return { unreadable: projectPath(root, manifest.file) };
  }
  if (manifest.bundledApp || isUnpublishedScript(manifest, filename)) {
    return {};
  }
  const developmentOnly = [...manifest.development].filter((name) => !manifest.runtime.has(name));
  return {
    'dev-only': JSON.stringify(developmentOnly),
    hint: exceptionHint(DEV_DEPENDENCY_RULE, file),
  };
}

function jsdocFacts(_filename: string, options: readonly unknown[]): Record<string, string> {
  return { jsdoc: optionFlag(options, 'jsdoc') };
}

function boundaryGuardFacts(
  filename: string,
  options: readonly unknown[],
  project: FactProject,
): Record<string, string> {
  const { phrase, example, call, accepted } = validationBehavior(fileLibraries(filename, project));
  return {
    jsdoc: optionFlag(options, 'jsdoc'),
    phrase,
    example,
    call,
    libraries: JSON.stringify(accepted),
  };
}

function commentFacts(_filename: string, options: readonly unknown[]): Record<string, string> {
  return {
    'jsdoc-types': optionFlag(options, 'jsdocTypes'),
    'suppressions-only': optionFlag(options, 'suppressionsOnly'),
    validation: validationName(),
  };
}

function compositionRootFacts(
  filename: string,
  options: readonly unknown[],
): Record<string, string> {
  return { 'composition-root': String(isCompositionRootFile({ filename, options })) };
}

function mainFolderFacts(_filename: string, options: readonly unknown[]): Record<string, string> {
  return {
    'source-roots': JSON.stringify(Reflect.get(Object(options[0]), 'sourceRoots') ?? null),
    react: optionFlag(options, 'react'),
  };
}

function loggerFacts(
  filename: string,
  _options: readonly unknown[],
  project: FactProject,
): Record<string, string> {
  return { loggers: JSON.stringify(fileLibraries(filename, project)?.logger ?? []) };
}

function placeholderFacts(
  filename: string,
  _options: readonly unknown[],
  { root }: FactProject,
): Record<string, string> {
  return { production: String(!isNonProductionPath(path.relative(root, filename))) };
}

const SYNTAX_BAN: EngineRule = { facts: syntaxBanFacts, supports: knownSelectors };

export const MODULE_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-comments', { facts: commentFacts }],
  ['file-name-casing', { facts: fileNameCasingFacts }],
  ['no-generic-name', {}],
  ['no-dev-dependency-in-production', { facts: devDependencyFacts }],
  ['no-tri-state-boolean', { facts: jsdocFacts }],
  ['no-compatibility-shim', { facts: jsdocFacts }],
  ['no-singular-and-plural-prop', {}],
  ['no-handwritten-boundary-guard', { facts: boundaryGuardFacts }],
  ['no-unvalidated-schema-field', {}],
  ['no-module-level-mutable-state', { facts: compositionRootFacts }],
  ['no-repeated-string-literal', {}],
  ['no-undefined-only-env-check', { facts: compositionRootFacts }],
  ['no-unknown-main-folder', { facts: mainFolderFacts }],
  ['no-single-folder-config-lookup', {}],
  ['no-falsy-error-check', {}],
  ['no-dropped-log-arguments', { facts: loggerFacts }],
  ['no-interpolated-log-message', { facts: loggerFacts }],
  ['no-unsafe-path-join', {}],
  ['no-shell-string-command', {}],
  ['no-promise-chain', SYNTAX_BAN],
  ['no-default-export', SYNTAX_BAN],
  ['no-null', SYNTAX_BAN],
  ['no-placeholder-implementation', { facts: placeholderFacts }],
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
