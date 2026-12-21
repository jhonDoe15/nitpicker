import {
  BUILD_TAG,
  GO_EXCEPTION_RULES,
  GO_LINT_TOOLS,
  GO_LINTER_TOOLS,
  GO_SETTING_KEYS,
  validateGoConfig,
} from './catalog/go-config.mts';
import { FORMATTERS } from './catalog/go-formatter-names.mts';
import { goLabels, isBroadGoRule } from './catalog/go-labels.mts';

export const descriptor = {
  validate: validateGoConfig,
  labels: goLabels,
  isBroadRule: isBroadGoRule,
  lintTools: GO_LINTER_TOOLS,
  settings: {
    buildTag: BUILD_TAG,
    exceptionRules: GO_EXCEPTION_RULES,
    formatters: FORMATTERS,
    keys: GO_SETTING_KEYS,
    lintTools: GO_LINT_TOOLS,
  },
};
