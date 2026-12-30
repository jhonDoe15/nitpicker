import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  checkoutModulePath,
  checkoutModuleUrl,
} from '../../../../../../shared/paths/checkout-module.mts';
import type { Environment } from '../../../../../../shared/processes/environment.mts';
import { PROJECT_LAYER_VARIABLE } from '../../../lint-engine/project-layer.mts';

const SHIPPED_CONFIG = fileURLToPath(
  checkoutModuleUrl(new URL('../../../../preset/defaults/eslint.config.mjs', import.meta.url)),
);
const POLICY_CONFIG = 'NITPICKER_DIFF_ESLINT_POLICY_CONFIG';
/** What makes a lint config of more than nitpicker's own policy, which only ESLint can evaluate. */
const ADDITIONS = [
  'NITPICKER_DIFF_ESLINT_EXTRA_POLICY_CONFIG',
  'NITPICKER_DIFF_ESLINT_ONLY_RULES',
  PROJECT_LAYER_VARIABLE,
];

/** Whether a lint is by nitpicker's own policy alone, which the engine holds as data. */
export function isShippedPolicy(environment: Environment): boolean {
  return (
    checkoutModulePath(path.resolve(environment[POLICY_CONFIG] ?? '')) === SHIPPED_CONFIG &&
    ADDITIONS.every((name) => (environment[name] ?? '') === '')
  );
}
