import {
  packageDependsOn,
  projectSourceMatches,
  usesReactCompiler,
} from '../../rules/react/support/package-facts.mts';
import { renderedPerItemElsewhere } from '../../rules/react/support/render-sites.mts';
import {
  CLIENT_DIRECTIVE,
  SERVER_COMPONENT_PACKAGES,
} from '../../rules/react/purity/react-no-uncached-use-promise.mts';
import { UNESCAPED_SETTING } from '../../rules/react/i18n/react-i18next-escape-value.mts';
import { serverRendered } from '../../rules/react/hydration/react-no-hydration-mismatch.mts';
import { optionFacts } from '../fact-builders.mts';
import type { EngineRule } from '../typed/rule-facts.mts';

const WITHOUT_REACT_COMPILER: EngineRule = {
  conditions: { 'without-react-compiler': (_value, filename) => !usesReactCompiler(filename) },
};

export const REACT_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['no-runtime-exclusive-props-check', {}],
  [
    'react-i18next-escape-value',
    {
      conditions: {
        'i18next-escapes': (_value, filename) =>
          packageDependsOn(filename, ['react-i18next']) &&
          !projectSourceMatches(filename, UNESCAPED_SETTING),
      },
    },
  ],
  ['react-no-direct-dom', {}],
  ['react-no-dropped-effect-handle', { needs: 'types' }],
  ['react-no-hardcoded-colors', {}],
  ['react-no-eager-initial-value', {}],
  [
    'react-no-hydration-mismatch',
    { conditions: { 'server-rendered': (_value, filename) => serverRendered(filename) } },
  ],
  [
    'react-no-literal-id-in-list-component',
    {
      conditions: {
        'rendered-per-item-elsewhere': (exportName, filename) =>
          renderedPerItemElsewhere(filename, exportName),
      },
    },
  ],
  ['react-no-random-key', {}],
  ['react-no-render-side-effect', {}],
  ['react-no-out-of-order-response', {}],
  ['react-no-stale-state-update', {}],
  [
    'react-no-uncached-use-promise',
    {
      conditions: {
        'renders-on-client': (_value, filename) =>
          !(
            packageDependsOn(filename, SERVER_COMPONENT_PACKAGES) ||
            projectSourceMatches(filename, CLIENT_DIRECTIVE)
          ),
      },
    },
  ],
  ['react-no-unstable-hook-dependency', WITHOUT_REACT_COMPILER],
  ['react-no-unstable-memo-props', WITHOUT_REACT_COMPILER],
  ['react-no-unstable-selector-result', {}],
  ['react-no-unstable-store-subscribe', WITHOUT_REACT_COMPILER],
  ['react-pure-state-updater', {}],
  ['react-single-styling-approach', { facts: optionFacts('approach') }],
];
