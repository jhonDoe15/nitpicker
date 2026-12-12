import { JAVA_CONVENTIONS } from '../../languages/java/catalog/conventions/java-conventions.mts';
import { KOTLIN_CONVENTIONS } from '../../languages/java/catalog/conventions/kotlin-conventions.mts';
import { PYTHON_CONVENTIONS } from '../../languages/python/catalog/python-conventions.mts';
import {
  JAVASCRIPT_CONVENTIONS,
  TYPESCRIPT_CONVENTIONS,
} from '../../languages/typescript/conventions/typescript-conventions.mts';
import { eslintConfigStyle } from '../../languages/typescript/preset/eslint-project/eslint-style.mts';
import { scriptProjectToolNotices } from '../../languages/typescript/preset/project-tools/ignored-notices.mts';
import {
  dependencyVersionNotices,
  jscpdIgnoredNotices,
  strykerIgnoredNotices,
  testsIgnoredNotices,
  typescriptIgnoredNotices,
  type Notices,
} from './typed/style-views.mts';
import type {
  ConventionDefinition,
  StyleContext,
  StyleFactory,
  StyleParts,
} from './typed/convention-types.mts';
import type { Convention } from '../../shared/conventions/convention-types.mts';
import { languageEntry } from '../languages/language-table.mts';

const TYPESCRIPT = 'typescript';
const JAVASCRIPT = 'javascript';

const BY_PRESET = new Map<string, readonly ConventionDefinition[]>([
  [TYPESCRIPT, TYPESCRIPT_CONVENTIONS],
  [JAVASCRIPT, JAVASCRIPT_CONVENTIONS],
  ['java', JAVA_CONVENTIONS],
  ['kotlin', [...JAVA_CONVENTIONS, ...KOTLIN_CONVENTIONS]],
  ['python', PYTHON_CONVENTIONS],
]);

export function conventionDefinitions(preset = TYPESCRIPT): readonly ConventionDefinition[] {
  return BY_PRESET.get(preset) ?? [];
}

const SCRIPT_CONVENTIONS = new Map<string, readonly Convention[]>([
  [TYPESCRIPT, TYPESCRIPT_CONVENTIONS],
  [JAVASCRIPT, JAVASCRIPT_CONVENTIONS],
]);

export function measuredConventions(preset = TYPESCRIPT): readonly Convention[] {
  return (
    SCRIPT_CONVENTIONS.get(preset) ?? languageEntry(preset)?.conventions?.(preset).definitions ?? []
  );
}

function noticeStyle(notices: Notices): StyleFactory {
  return (context: StyleContext) => ({
    unused: {},
    project: {},
    note: () => undefined,
    summary: () => notices(context),
  });
}

const jscpdStyle = noticeStyle(({ config, projectRoot }) =>
  jscpdIgnoredNotices(config, projectRoot),
);
const scriptStyle = noticeStyle((context: StyleContext) => [
  ...typescriptIgnoredNotices(context),
  ...strykerIgnoredNotices(context),
  ...testsIgnoredNotices(context),
  ...dependencyVersionNotices(context),
]);
const scriptProjectToolStyle = noticeStyle(scriptProjectToolNotices);

const STYLES_BY_PRESET = new Map<string, readonly StyleFactory[]>([
  [TYPESCRIPT, [scriptStyle, eslintConfigStyle, jscpdStyle, scriptProjectToolStyle]],
  [JAVASCRIPT, [scriptStyle, eslintConfigStyle, jscpdStyle, scriptProjectToolStyle]],
]);

function stylesOf(preset: string): readonly StyleFactory[] | undefined {
  const styles = languageEntry(preset)?.conventions?.(preset).styles;
  return (
    STYLES_BY_PRESET.get(preset) ?? (styles === undefined ? undefined : [...styles, jscpdStyle])
  );
}
const NO_STYLE: StyleParts = { unused: {}, project: {}, note: () => undefined };

function mergedStyle(styles: readonly StyleParts[]): StyleParts {
  const derivers = styles.flatMap(({ derive }) => (derive === undefined ? [] : [derive]));
  return {
    unused: Object.fromEntries(styles.flatMap(({ unused }) => Object.entries(unused))),
    project: Object.fromEntries(styles.flatMap(({ project }) => Object.entries(project))),
    note: (id: string, choice: unknown) => styles.map(({ note }) => note(id, choice)).find(Boolean),
    summary: (conventions: unknown) =>
      styles.flatMap(({ summary }) => summary?.(conventions) ?? []),
    derive: (detected: unknown) =>
      Object.fromEntries(derivers.flatMap((derive) => Object.entries(derive(detected)))),
  };
}

export function conventionStyle(preset: string | undefined, context: StyleContext): StyleParts {
  const styles = stylesOf(preset ?? TYPESCRIPT)?.map((style) => style(context));
  return styles === undefined ? NO_STYLE : mergedStyle(styles);
}
