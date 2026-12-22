import {
  PRESET_DESCRIPTORS,
  isPresetId,
  type LanguageId,
} from '../../shared/languages/presets.mts';
import type { LanguageEntry, LanguageModule } from './language-entry.mts';

type Loader = () => Promise<LanguageModule>;

const LOADERS: Readonly<Partial<Record<LanguageId, Loader>>> = {
  java: () => import('../../languages/java/entry.mts'),
  python: () => import('../../languages/python/entry.mts'),
  go: () => import('../../languages/go/entry.mts'),
  rust: () => import('../../languages/rust/entry.mts'),
  typescript: () => import('../../languages/typescript/entry.mts'),
};

/** The preset a config that names none runs. */
export const DEFAULT_PRESET = 'typescript';

function hasLoader(language: string): language is LanguageId {
  return Object.hasOwn(LOADERS, language);
}

const loaded = new Map<string, LanguageEntry>();

function languageOfPreset(requested: string | undefined): string | undefined {
  const preset = requested ?? DEFAULT_PRESET;
  if (!isPresetId(preset)) {
    return undefined;
  }
  const { language } = PRESET_DESCRIPTORS[preset];
  return hasLoader(language) ? language : undefined;
}

function missingLanguages(presets: readonly (string | undefined)[]): string[] {
  const languages = presets.map(languageOfPreset).filter((name) => name !== undefined);
  return [...new Set(languages)].filter((language) => !loaded.has(language));
}

/** Whether a preset can run now: its language is loaded, or it names no language. */
export function presetReady(preset: string | undefined): boolean {
  return missingLanguages([preset]).length === 0;
}

/** Loads the entries of the languages these presets need, once per process. */
export async function loadLanguages(presets: readonly (string | undefined)[]): Promise<void> {
  const missing = missingLanguages(presets);
  for (const [language, loader] of Object.entries(LOADERS)) {
    if (missing.includes(language)) {
      loaded.set(language, (await loader()).entry);
    }
  }
}

/**
 * The entry of a preset's language (no preset means typescript), or undefined for a name that is no
 * preset. A language that was not loaded first (withLanguages, loadLanguages) throws, as its code is
 * not imported.
 */
export function languageEntry(preset: string | undefined): LanguageEntry | undefined {
  const language = languageOfPreset(preset);
  if (language === undefined) {
    return undefined;
  }
  const entry = loaded.get(language);
  if (entry === undefined) {
    const ran = String(preset);
    throw new Error(`the ${language} language was not loaded before the ${ran} preset ran`);
  }
  return entry;
}

async function afterLoading<T>(
  presets: readonly (string | undefined)[],
  run: () => T,
): Promise<Awaited<T>> {
  await loadLanguages(presets);
  return await run();
}

/** Runs `run` once the presets' languages are loaded: at once when they are, else after loading. */
export function withLanguages<T>(
  presets: readonly (string | undefined)[],
  run: () => T,
): T | Promise<Awaited<T>> {
  return missingLanguages(presets).length === 0 ? run() : afterLoading(presets, run);
}

/**
 * Runs a diff run once its presets' languages are loaded, and the default preset's too: a base
 * config that names no preset falls back to it.
 */
export function withRunLanguages<T>(
  presets: readonly (string | undefined)[],
  run: () => T,
): T | Promise<Awaited<T>> {
  return withLanguages([...presets, DEFAULT_PRESET], run);
}

/** The entries of the loaded languages, in a fixed order. */
export function loadedEntries(): LanguageEntry[] {
  return Object.keys(LOADERS).flatMap((language) => {
    const entry = loaded.get(language);
    return entry === undefined ? [] : [entry];
  });
}

/** Loads every language, for tools and tests that run any preset. */
export async function loadAllLanguages(): Promise<void> {
  await loadLanguages(Object.keys(LOADERS));
}
