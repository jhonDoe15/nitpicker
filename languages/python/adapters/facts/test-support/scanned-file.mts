import { JSON_NULL } from '../../analysis/typed/json-null.mts';
import type { ScannedFile } from '../typed/facts-types.mts';

export function scannedFile(extra: Partial<ScannedFile> = {}): ScannedFile {
  return {
    imports: [],
    definitions: [],
    qualifiedUses: [],
    exports: { all: JSON_NULL, reexports: [] },
    script: false,
    docComments: [],
    ...extra,
  };
}
