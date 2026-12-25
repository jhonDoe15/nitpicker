import {
  RUST_EXCEPTION_RULES,
  RUST_LINT_TOOLS,
  validateRustConfig,
} from './catalog/rust-config.mts';
import { rustLabels } from './catalog/rust-labels.mts';

export const descriptor = {
  validate: validateRustConfig,
  labels: rustLabels,
  spanCommands: [
    {
      command: 'rust-structure',
      extensions: ['.rs'],
      input: 'list' as const,
    },
  ],
  settings: { exceptionRules: RUST_EXCEPTION_RULES, lintTools: RUST_LINT_TOOLS },
};
