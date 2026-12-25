import type { TSESLint } from '@typescript-eslint/utils';
import { libraryBinding as untypedLibraryBinding } from '../../../libraries/module-bindings.mts';
import { stringSourceBinding, type LibraryBinding } from '../typed/node-views.mts';

export type { LibraryBinding };
export function libraryBinding(
  variable: TSESLint.Scope.Variable | undefined,
  packages: readonly string[],
): LibraryBinding | undefined {
  return stringSourceBinding(untypedLibraryBinding(variable, packages));
}
