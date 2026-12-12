import type { EngineRule } from '../typed/rule-facts.mts';

const DEFAULT_COMPLEXITY_LIMIT = 15;

const COGNITIVE_COMPLEXITY: EngineRule = {
  facts: (_filename, [limit]) => ({
    max: String(typeof limit === 'number' ? limit : DEFAULT_COMPLEXITY_LIMIT),
  }),
};

const MAGIC_NUMBERS: EngineRule = {
  facts: (_filename, [options]) => ({ options: JSON.stringify(options ?? {}) }),
};

function needsTypesOrUsage(option: unknown): boolean {
  const modifiers: unknown = Reflect.get(Object(option), 'modifiers');
  return (
    Reflect.get(Object(option), 'types') !== undefined ||
    (Array.isArray(modifiers) && modifiers.includes('unused'))
  );
}

const NAMING_CONVENTION: EngineRule = {
  facts: (_filename, options) => ({ options: JSON.stringify(options) }),
  supports: (options) => !options.some(needsTypesOrUsage),
};

const TYPED: EngineRule = { needs: 'types' };

export const LOGIC_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['cognitive-complexity', COGNITIVE_COMPLEXITY],
  ['no-magic-numbers', MAGIC_NUMBERS],
  ['naming-convention', NAMING_CONVENTION],
  ['simpler-boolean-logic', TYPED],
  ['shorter-boolean-logic', TYPED],
];
