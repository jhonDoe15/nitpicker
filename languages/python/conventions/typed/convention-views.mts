import type { NitpickerConfig } from '../../../../shared/values/config-types.mts';
import { optionalText } from '../../../../shared/values/readers.mts';
import { MEASURED_PYTHON_CONVENTIONS as UNTYPED_CONVENTIONS } from '../measured-conventions.mts';
import { pythonStyle as untypedStyle } from '../python-style.mts';

type Convention = { id: string; measure: (text: string) => string | undefined };

export const PYTHON_CONVENTIONS: readonly Convention[] = UNTYPED_CONVENTIONS.map((convention) => ({
  id: convention.id,
  measure: (text: string) => optionalText(convention.measure?.(text, '')),
}));

export function pythonStyle(input: { config: NitpickerConfig; projectRoot: string }): {
  summary: (conventions: object) => readonly string[];
} {
  const parts = untypedStyle(input);
  return { summary: (conventions: object) => parts.summary?.(conventions) ?? [] };
}
