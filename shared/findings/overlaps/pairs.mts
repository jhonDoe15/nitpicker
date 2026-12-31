export type Overlap = {
  readonly primary: { readonly tool: string; readonly rule: string };
  readonly secondary: {
    readonly tool: string;
    readonly rule: string;
    readonly messageStartsWith?: string;
  };
};

const SILENT_CATCH = { tool: 'eslint-errors', rule: 'nitpicker/no-silent-catch' };
const LOG_AND_RETHROW = { tool: 'eslint-errors', rule: 'nitpicker/no-log-and-rethrow' };
const LINT_TOOL = 'eslint-lint';
const OUTLIVED = { tool: 'structure', rule: 'work-outlives-timeout' };
const CATCH_PARAMETER = 'Catch parameter';
const STORED_SECRET = { tool: 'structure', rule: 'stored-secret-in-response' };

export const CROSS_TOOL_OVERLAPS: readonly Overlap[] = [
  {
    primary: SILENT_CATCH,
    secondary: {
      tool: LINT_TOOL,
      rule: '@typescript-eslint/no-unused-vars',
      messageStartsWith: CATCH_PARAMETER,
    },
  },
  {
    primary: SILENT_CATCH,
    secondary: { tool: LINT_TOOL, rule: 'no-unused-vars', messageStartsWith: CATCH_PARAMETER },
  },
  {
    primary: SILENT_CATCH,
    secondary: { tool: LINT_TOOL, rule: 'no-empty' },
  },
  {
    primary: LOG_AND_RETHROW,
    secondary: { tool: 'eslint-logging', rule: 'nitpicker/structured-catch-logging' },
  },
  {
    primary: { tool: LINT_TOOL, rule: 'nitpicker/timeout-abandons-operation' },
    secondary: OUTLIVED,
  },
  {
    primary: { tool: LINT_TOOL, rule: 'nitpicker/no-retry-without-idempotency' },
    secondary: OUTLIVED,
  },
  {
    primary: STORED_SECRET,
    secondary: { tool: LINT_TOOL, rule: 'nitpicker/handler-entity-type' },
  },
];
