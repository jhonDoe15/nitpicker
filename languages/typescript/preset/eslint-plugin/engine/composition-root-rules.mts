import { parseJson, textsOf } from '../../../../../shared/values/readers.mts';
import { isEntryPoint } from '../rules/service-locator/entry-points.mts';
import { jsonFacts, optionFacts } from './fact-builders.mts';
import type { EngineRule } from './typed/rule-facts.mts';

export const COMPOSITION_ROOT_RULES: readonly (readonly [string, EngineRule])[] = [
  [
    'no-production-console',
    {
      asks: true,
    },
  ],
  [
    'no-branch-in-composition-root',
    {
      asks: true,
    },
  ],
  [
    'no-process-access-outside-composition-root',
    {
      settings: optionFacts('allowImportMetaEnv', 'allowBundlerEnv'),
      asks: true,
    },
  ],
  [
    'no-managed-resource-construction-outside-composition-roots',
    {
      asks: true,
    },
  ],
  [
    'no-service-locator',
    {
      needs: 'types',
      asks: true,
      settings: jsonFacts('entryPoints'),
      conditions: {
        'not-entry-point': (value, filename) => !isEntryPoint(filename, textsOf(parseJson(value))),
      },
    },
  ],
];
