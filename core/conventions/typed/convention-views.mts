import type { NitpickerConfig } from '../../../shared/values/config-types.mts';
import type { ResolvedLayout } from './convention-types.mts';
import { typescriptRuntime } from '../../languages/typescript-runtime.mts';
import { DESCRIPTORS } from '../../languages/descriptors.mts';

type LayoutResolver = (
  layout: object | undefined,
  exclude: string[] | undefined,
  options: object,
) => ResolvedLayout;

export const isJavascriptPolicy: (policy: NitpickerConfig) => boolean =
  DESCRIPTORS.typescript.settings.isJavascriptPolicy;

export const builtInExcludedGlobs: readonly string[] = typescriptRuntime.builtInExcludedGlobs;

export const prettierPatterns: (layout: ResolvedLayout) => string[] =
  typescriptRuntime.prettierPatterns;

export const resolveLayout: LayoutResolver = typescriptRuntime.resolveLayout;
