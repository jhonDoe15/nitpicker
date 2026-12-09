import {
  packageDependsOn,
  projectSourceMatches,
} from '../../rules/react/support/package-facts.mts';
import { renderedPerItemElsewhere } from '../../rules/react/support/render-sites.mts';
import {
  CLIENT_DIRECTIVE,
  SERVER_COMPONENT_PACKAGES,
} from '../../rules/react/purity/react-no-uncached-use-promise.mts';
import type { EngineRule } from '../typed/rule-facts.mts';

export const REACT_ENGINE_RULES: readonly (readonly [string, EngineRule])[] = [
  ['react-no-direct-dom', {}],
  ['react-no-eager-initial-value', {}],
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
  ['react-pure-state-updater', {}],
];
