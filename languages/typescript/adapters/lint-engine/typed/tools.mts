import type { EslintOptions } from '../../eslint/arguments.mts';
export { projectLayerValue } from '../project-layer.mts';

export type LintEngineOptions = Pick<
  EslintOptions,
  'projectRoot' | 'liveProjectRoot' | 'configRelativePath' | 'environment' | 'patterns'
> & { readonly timeoutMs: number | undefined; readonly eslintCliPath?: string | undefined };

export type RunEslintCli = (
  patterns: readonly string[],
  extraEnvironment?: Readonly<Record<string, string>>,
) => Promise<unknown>;
