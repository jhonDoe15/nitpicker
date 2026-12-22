import { DEFAULT_PRESET } from '../../languages/language-table.mts';
import { JVM_MARKERS } from '../discovery/jvm-builds.mts';
import { PYTHON_PROJECT_MARKERS } from '../discovery/python-projects.mts';
import {
  PRESET_LIST,
  PRESET_DESCRIPTORS,
  isPresetId,
  type PresetId,
} from '../../../shared/languages/presets.mts';

export type Language = {
  readonly name: string;
  readonly file: RegExp;
  readonly markers: readonly string[];
};

const SCRIPT_MARKERS = ['package.json'];
const MARKERS: Readonly<Record<PresetId, readonly string[]>> = {
  typescript: SCRIPT_MARKERS,
  javascript: SCRIPT_MARKERS,
  python: PYTHON_PROJECT_MARKERS,
  java: JVM_MARKERS,
  kotlin: JVM_MARKERS,
  go: ['go.mod'],
  rust: ['Cargo.toml'],
};
export const LANGUAGES: readonly Language[] = PRESET_LIST.map(({ id, title, file }) => ({
  name: title,
  file,
  markers: MARKERS[id],
}));

export function checkedLanguages(preset: string | undefined): readonly string[] {
  const id = preset ?? DEFAULT_PRESET;
  return isPresetId(id)
    ? PRESET_DESCRIPTORS[id].checks.map((checked) => PRESET_DESCRIPTORS[checked].title)
    : [];
}

export function presetChecksFile(preset: string | undefined, file: string): boolean {
  const id = preset ?? DEFAULT_PRESET;
  return (
    isPresetId(id) &&
    PRESET_DESCRIPTORS[id].checks.some((checked) => PRESET_DESCRIPTORS[checked].file.test(file))
  );
}
