import type { NearMatch } from '../near-types.mts';
import { areExamplePrograms } from './example-programs.mts';
import { isPlatformVariant } from './platform-variants.mts';
import { areTranslations } from './translations.mts';
import { isOtherVersion } from './version-folders.mts';

export function isKeptApart(match: NearMatch): boolean {
  const { pair } = match;
  return (
    pair.every(({ test }) => test === true) ||
    isPlatformVariant(pair) ||
    isOtherVersion(pair) ||
    areExamplePrograms(pair) ||
    areTranslations(match)
  );
}
