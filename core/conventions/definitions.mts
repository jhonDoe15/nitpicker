import { textsOf } from '../../shared/values/readers.mts';
import { jscpdIgnoredNotices } from '../../shared/conventions/tool-precedence.mts';
import { noticeStyle } from './typed/notice-style.mts';
import type {
  ConventionDefinition,
  StyleContext,
  StyleFactory,
  StyleParts,
} from './typed/convention-types.mts';
import type { Convention } from '../../shared/conventions/convention-types.mts';
import { DEFAULT_PRESET, languageEntry } from '../languages/language-table.mts';
import { descriptorOf } from '../languages/descriptors.mts';

export function conventionDefinitions(preset = DEFAULT_PRESET): readonly ConventionDefinition[] {
  return descriptorOf(preset)?.conventions?.(preset) ?? [];
}

export function measuredConventions(preset = DEFAULT_PRESET): readonly Convention[] {
  return languageEntry(preset)?.conventions?.(preset).definitions ?? [];
}

const jscpdStyle = noticeStyle(({ config, projectRoot }) =>
  jscpdIgnoredNotices(config, projectRoot),
);

function stylesOf(preset: string): readonly StyleFactory[] | undefined {
  const styles = languageEntry(preset)?.conventions?.(preset).styles;
  return styles === undefined ? undefined : [...styles, jscpdStyle];
}
const NO_STYLE: StyleParts = { unused: {}, project: {}, note: () => undefined };

function mergedStyle(styles: readonly StyleParts[]): StyleParts {
  const derivers = styles.flatMap(({ derive }) => (derive === undefined ? [] : [derive]));
  return {
    unused: Object.fromEntries(styles.flatMap(({ unused }) => Object.entries(unused))),
    project: Object.fromEntries(styles.flatMap(({ project }) => Object.entries(project))),
    note: (id: string, choice: unknown) => styles.map(({ note }) => note(id, choice)).find(Boolean),
    summary: (conventions: unknown) =>
      styles.flatMap(({ summary }) => textsOf(summary?.(conventions))),
    derive: (detected: unknown) =>
      Object.fromEntries(derivers.flatMap((derive) => Object.entries(derive(detected)))),
  };
}

export function conventionStyle(preset: string | undefined, context: StyleContext): StyleParts {
  const styles = stylesOf(preset ?? DEFAULT_PRESET)?.map((style) => style(context));
  return styles === undefined ? NO_STYLE : mergedStyle(styles);
}
