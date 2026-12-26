import { setupUsesDom, type ModuleAlias } from './module-closure.mts';
import { registeredEnvironment as registeredRegistrar } from '../../../../test-environment/global-dom/global-dom.mts';
type AliasFind = string | { readonly pattern: string; readonly flags?: string };
export type EnvironmentOptions = {
  readonly runner?: string;
  readonly environment?: string;
  readonly globalDom?: string;
  readonly setupFiles?: readonly string[];
  readonly aliases?: readonly { readonly find: AliasFind; readonly replacement: string }[];
};

export const DOM_ENVIRONMENTS: ReadonlySet<string> = new Set(['jsdom', 'happy-dom']);

function registeredEnvironment(specifier: string): string | undefined {
  const name = registeredRegistrar(specifier);
  return typeof name === 'string' ? name : undefined;
}

function isDomEnvironment(name: string | undefined): boolean {
  return name !== undefined && DOM_ENVIRONMENTS.has(name);
}

export function bundlerAliases(options: EnvironmentOptions | undefined): ModuleAlias[] {
  return (options?.aliases ?? []).map(({ find, replacement }) => ({
    find: typeof find === 'string' ? find : new RegExp(find.pattern, find.flags),
    replacement,
  }));
}

export function projectSetupUsesDom(
  options: EnvironmentOptions | undefined,
  cwd: string,
  aliases: readonly ModuleAlias[],
): boolean {
  return (
    isDomEnvironment(options?.environment) &&
    setupUsesDom(
      (options?.setupFiles ?? []).filter((entry) => registeredEnvironment(entry) === undefined),
      cwd,
      aliases,
    )
  );
}
