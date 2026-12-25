import type { Linter } from 'eslint';
import { builtInExcludedGlobs } from '../../layout.mts';
import { tseslint } from '../registry/policy-plugins.mts';
import { adapterGlobsFor } from '../strict-adapters.mts';
import { strictTestConfigFor } from '../strict-tests.mts';
import { strictSyntaxConfig } from '../strict.mts';
import { domainGlobsFor } from '../strict/strict-domain.mts';

const PARSER: Linter.Config = { languageOptions: { parser: tseslint.parser } };

function scopeConfig(globs: readonly string[]): Linter.Config[] {
  const entries = strictSyntaxConfig().filter(({ files }) => files?.[0] === globs[0]);
  return [{ ignores: builtInExcludedGlobs }, PARSER, ...entries];
}

export const strictDomainConfig = scopeConfig(domainGlobsFor(['src']));

export const strictAdaptersConfig = scopeConfig(adapterGlobsFor(['src']));

export const strictTestsConfig: Linter.Config[] = [PARSER, ...strictTestConfigFor()];
