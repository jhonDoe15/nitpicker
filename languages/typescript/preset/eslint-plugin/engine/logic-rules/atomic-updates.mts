import type { EngineRule } from '../typed/rule-facts.mts';

const DISABLED_GLOBAL = 'off';

function declaredGlobals(globals: Readonly<Record<string, string>> = {}): string {
  return Object.entries(globals)
    .filter(([, access]) => access !== DISABLED_GLOBAL)
    .map(([name]) => name)
    .join(',');
}

export const ATOMIC_UPDATES: EngineRule = {
  facts: (_filename, [options], project) => ({
    allowProperties: String(Reflect.get(Object(options), 'allowProperties') === true),
    globals: declaredGlobals(project.globals),
  }),
};
