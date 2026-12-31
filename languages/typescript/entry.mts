import type { LanguageEntry } from '../../core/languages/language-entry.mts';
import { analyzersOf } from '../../shared/values/analyzers.mts';
import { SCRIPT_STYLES } from './conventions/styles/script-styles.mts';
import { descriptor } from './descriptor.mts';
import { TYPESCRIPT_RECIPES } from './fix/recipes/typescript-recipes.mts';
import { fixTypeScript } from './fix/typescript-fix.mts';
import { configuredAnalyzers, javascriptAnalyzers } from './preset/diff/configured-analyzers.mts';
import {
  lintsWithoutEngine,
  withoutTypecheckCarrier,
} from './preset/diff/compiler/typecheck-carrier.mts';
import { withOwnTypecheckProgram } from './preset/diff/memory-scales.mts';
import { outsideRootsNotices } from './preset/notices/outside-roots-notice.mts';
import { typescriptDoctor } from './doctor/typescript-doctor.mts';

const JAVASCRIPT = 'javascript';

export const entry: LanguageEntry = {
  doctor: typescriptDoctor,
  analyzers: (config, environment) =>
    analyzersOf(
      config.preset === JAVASCRIPT
        ? javascriptAnalyzers(environment)
        : configuredAnalyzers(environment),
    ),
  configureAnalyzer(analyzer, config) {
    const checked = withOwnTypecheckProgram(analyzer, config.tools?.['typescript']);
    return lintsWithoutEngine(config.tools?.['eslint'])
      ? withoutTypecheckCarrier(checked)
      : checked;
  },
  fix: fixTypeScript,
  notices: (config, headPolicy) => (changedFiles) =>
    config.preset === JAVASCRIPT ? [] : outsideRootsNotices(changedFiles, headPolicy),
  recipes: TYPESCRIPT_RECIPES,
  conventions: (preset) => ({
    definitions: descriptor.conventions(preset),
    styles: SCRIPT_STYLES,
  }),
};
