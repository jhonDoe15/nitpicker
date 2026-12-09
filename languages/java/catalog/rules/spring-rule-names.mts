export const OPEN_IN_VIEW_RULE = 'open-in-view';
export const MISSING_ENABLE_RULE = 'missing-enable';
export const DATASOURCE_WITHOUT_TIMEOUT_RULE = 'datasource-without-timeout';
export const UNBOUND_PROPERTY_RULE = 'unbound-property';
export const UNTRIMMED_REQUEST_TEXT_RULE = 'untrimmed-request-text';
export const DDL_AUTO_RULE = 'ddl-auto';
export const RISKY_STARTUP_FLAGS_RULE = 'risky-startup-flags';
export const ACTUATOR_EXPOSURE_RULE = 'actuator-exposure';
export const ERROR_DETAILS_RULE = 'error-details';
export const UNSAFE_DIAGNOSTICS_RULE = 'unsafe-diagnostics';
export const ACTIVE_PROFILE_RULE = 'active-profile';
export const LITERAL_SECRET_RULE = 'literal-secret';
export const SPRING_TOOL = 'spring';
export const SPRING_CONFIG_RULES: readonly string[] = [
  OPEN_IN_VIEW_RULE,
  MISSING_ENABLE_RULE,
  DATASOURCE_WITHOUT_TIMEOUT_RULE,
  UNBOUND_PROPERTY_RULE,
  UNTRIMMED_REQUEST_TEXT_RULE,
  DDL_AUTO_RULE,
  RISKY_STARTUP_FLAGS_RULE,
  ACTUATOR_EXPOSURE_RULE,
  ERROR_DETAILS_RULE,
  UNSAFE_DIAGNOSTICS_RULE,
  ACTIVE_PROFILE_RULE,
  LITERAL_SECRET_RULE,
];
export const SPRING_CONFIG_RULE_IDS = SPRING_CONFIG_RULES.map((rule) => `${SPRING_TOOL}/${rule}`);
