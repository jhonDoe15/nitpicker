export const TYPED_REACT_X_RULES: ReadonlySet<string> = new Set([
  'react-x/no-leaked-conditional-rendering',
]);

export const ENGINE_REACT_X_RULES: ReadonlySet<string> = new Set([
  ...TYPED_REACT_X_RULES,
  'react-dom/no-dangerously-set-innerhtml',
  'react-dom/no-missing-button-type',
  'react-dom/no-script-url',
  'react-dom/no-unsafe-target-blank',
  'react-hooks/exhaustive-deps',
  'react-hooks/rules-of-hooks',
  'react-web-api/no-leaked-event-listener',
  'react-web-api/no-leaked-intersection-observer',
  'react-web-api/no-leaked-interval',
  'react-web-api/no-leaked-resize-observer',
  'react-web-api/no-leaked-timeout',
  'react-x/immutability',
  'react-x/no-array-index-key',
  'react-x/no-class-component',
  'react-x/no-context-provider',
  'react-x/no-create-ref',
  'react-x/no-duplicate-key',
  'react-x/no-forward-ref',
  'react-x/no-missing-key',
  'react-x/no-nested-component-definitions',
  'react-x/no-nested-lazy-component-declarations',
  'react-x/no-unstable-context-value',
  'react-x/no-unstable-default-props',
  'react-x/purity',
  'react-x/refs',
  'react-x/set-state-in-render',
  'react-x/static-components',
]);

export function isReactXRuleOnEngine(ruleId: string): boolean {
  return ENGINE_REACT_X_RULES.has(ruleId);
}

export function isTypedReactXRule(ruleId: string): boolean {
  return TYPED_REACT_X_RULES.has(ruleId);
}
