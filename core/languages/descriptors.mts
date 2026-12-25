import { descriptor as go } from '../../languages/go/descriptor.mts';
import { descriptor as java } from '../../languages/java/descriptor.mts';
import { descriptor as python } from '../../languages/python/descriptor.mts';
import { descriptor as rust } from '../../languages/rust/descriptor.mts';
import { descriptor as typescript } from '../../languages/typescript/descriptor.mts';
import {
  PRESET_DESCRIPTORS,
  PRESET_LIST,
  isPresetId,
  type LanguageId,
  type PresetId,
} from '../../shared/languages/presets.mts';
import type { SpanCommand } from '../../shared/engine/spans/function-spans.mts';
import type { NitpickerConfig } from '../../shared/values/config-types.mts';
import type { PresetRule } from '../fix/typed/fix-types.mts';
import type { LanguageDescriptor } from './language-entry.mts';

/** The descriptor of every language, the one list in core that names the languages. */
export const DESCRIPTORS = {
  typescript,
  java,
  python,
  go,
  rust,
} satisfies Readonly<Record<LanguageId, LanguageDescriptor>>;

const LIST: readonly LanguageDescriptor[] = Object.values(DESCRIPTORS);

/** The presets of each language, in the order of the languages. */
export const LANGUAGE_PRESETS: readonly PresetId[] = Object.keys(DESCRIPTORS).flatMap((language) =>
  PRESET_LIST.filter((preset) => preset.language === language).map(({ id }) => id),
);

/** The descriptor of a preset's language; undefined for a name that is no preset. */
export function descriptorOf(preset: string | undefined): LanguageDescriptor | undefined {
  return isPresetId(preset) ? DESCRIPTORS[PRESET_DESCRIPTORS[preset].language] : undefined;
}

/** Runs the settings checks of every language on a config. */
export function validateLanguageSettings(config: NitpickerConfig): void {
  for (const { validate } of LIST) {
    validate?.(config);
  }
}

/** The labels a language gives a finding of one of its own tools, if it has a table for it. */
export function languageLabels(tool: string, rule: string): readonly string[] | undefined {
  return LIST.map(({ labels }) => labels?.(tool, rule)).find((labels) => labels !== undefined);
}

/** Whether a language marks the rule as one that checks broadly. */
export function isBroadRule(tool: string, rule: string): boolean {
  return LIST.some(({ isBroadRule: isBroad }) => isBroad?.(tool, rule) === true);
}

/** The lint tools that the languages run besides the ones core names. */
export function languageLintTools(): string[] {
  return LIST.flatMap(({ lintTools }) => lintTools ?? []);
}

export function languageSpanCommands(): SpanCommand[] {
  return LIST.flatMap(({ spanCommands }) => spanCommands ?? []);
}

/** The rules each language's selected fixers fix. */
export function languageFixers(): PresetRule[] {
  return LIST.flatMap(({ fixers }) => fixers ?? []);
}

/** The source and test roots of the head project that the languages read from its files. */
export function languageLayoutRoots(head: {
  readonly headPolicy: unknown;
  readonly headProjectRoot: string;
}): string[] {
  return LIST.flatMap(({ layoutRoots }) => layoutRoots?.(head) ?? []);
}

export type { HeadBuild, HeadCommit } from '../../languages/java/catalog/discovery/head-cone.mts';
