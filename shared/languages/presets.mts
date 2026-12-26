const TYPESCRIPT = 'typescript';
const JAVASCRIPT = 'javascript';
const JAVA = 'java';
const PYTHON = 'python';
const KOTLIN = 'kotlin';
const GO = 'go';
const RUST = 'rust';

export const PRESET_IDS = [TYPESCRIPT, JAVASCRIPT, JAVA, PYTHON, KOTLIN, GO, RUST] as const;

export type PresetId = (typeof PRESET_IDS)[number];

export type LanguageId = typeof TYPESCRIPT | typeof JAVA | typeof PYTHON | typeof GO | typeof RUST;

export type PresetDescriptor = {
  readonly id: PresetId;
  readonly language: LanguageId;
  readonly title: string;
  readonly file: RegExp;
  readonly checks: readonly PresetId[];
};

export type PresetFields = Omit<PresetDescriptor, 'id'>;

const SCRIPTS: readonly PresetId[] = [TYPESCRIPT, JAVASCRIPT];

export const PRESET_DESCRIPTORS: Readonly<Record<PresetId, PresetFields>> = {
  typescript: {
    language: TYPESCRIPT,
    title: 'TypeScript',
    file: /\.(?:ts|tsx|mts|cts)$/u,
    checks: SCRIPTS,
  },
  javascript: {
    language: TYPESCRIPT,
    title: 'JavaScript',
    file: /\.(?:js|jsx|mjs|cjs)$/u,
    checks: SCRIPTS,
  },
  java: { language: JAVA, title: 'Java', file: /\.java$/u, checks: [JAVA] },
  python: { language: PYTHON, title: 'Python', file: /\.py$/u, checks: [PYTHON] },
  kotlin: { language: JAVA, title: 'Kotlin', file: /\.kts?$/u, checks: [JAVA, KOTLIN] },
  go: { language: GO, title: 'Go', file: /\.go$/u, checks: [GO] },
  rust: { language: RUST, title: 'Rust', file: /\.rs$/u, checks: [RUST] },
};

export const PRESET_LIST: readonly PresetDescriptor[] = PRESET_IDS.map((id) => ({
  id,
  ...PRESET_DESCRIPTORS[id],
}));

const PRESET_NAMES = new Set<string>(PRESET_IDS);

export function isPresetId(value: string | undefined): value is PresetId {
  return value !== undefined && PRESET_NAMES.has(value);
}

export function presetTitle(preset: string): string {
  return isPresetId(preset) ? PRESET_DESCRIPTORS[preset].title : preset;
}
