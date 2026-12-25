import type { TSESLint, TSESTree } from '@typescript-eslint/utils';
import {
  initializer as untypedInitializer,
  libraryBinding as untypedLibraryBinding,
} from '../../../../libraries/module-bindings.mts';
import { isNode, stringSourceBinding, type LibraryBinding } from '../../typed/node-views.mts';

type Variable = TSESLint.Scope.Variable;

export function libraryBinding(
  variable: Variable | undefined,
  packages: readonly string[],
): LibraryBinding | undefined {
  return stringSourceBinding(untypedLibraryBinding(variable, packages));
}

export function initializerOf(variable: Variable | undefined): TSESTree.Node | undefined {
  const init = untypedInitializer(variable);
  return isNode(init) ? init : undefined;
}
