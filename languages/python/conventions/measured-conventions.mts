import type { Convention } from '../../../shared/conventions/convention-types.mts';
import { withMeasures } from '../../../shared/conventions/settings.mts';
import {
  PYTHON_CONVENTIONS,
  PYTHON_INDENTATION,
  PYTHON_QUOTES,
  PYTHON_SETTING_IDS,
} from '../catalog/python-conventions.mts';
import { lineLength } from './python-line-length.mts';
import { indentationWidth, stringQuotes } from './python-measures.mts';

export const MEASURED_PYTHON_CONVENTIONS: readonly Convention[] = withMeasures(PYTHON_CONVENTIONS, {
  [PYTHON_QUOTES]: { measure: stringQuotes },
  [PYTHON_SETTING_IDS.lineLength]: { measure: lineLength },
  [PYTHON_INDENTATION]: { measure: indentationWidth },
});
