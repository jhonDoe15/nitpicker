import type { NearHole, NearMatch, NearPair } from '../near-types.mts';

const LOCALE_FOLDER = /(?:^|\/)(?:locales?|i18n|l10n|langs?|nls|translations?)\//iu;
const LOCALE = /^[a-z]{2,3}(?:[-_](?:[a-z]{2}|[a-z]{4}|\d{3})){0,2}$/iu;
const EXTENSION = /\.\w+$/u;

function isText({ a, b }: NearHole): boolean {
  return [a, b].every(({ kind, literal }) => kind === 'literal' && literal === 'string');
}

function areOfTwoLanguages([here, other]: NearPair): boolean {
  const left = here.file.replace(EXTENSION, '').split('/');
  const right = other.file.replace(EXTENSION, '').split('/');
  const differing = left.flatMap((part, index) => {
    const twin = right[index] ?? '';
    return part === twin ? [] : [part, twin];
  });
  return (
    left.length === right.length &&
    differing.length > 0 &&
    differing.every((part) => LOCALE.test(part))
  );
}

export function areTranslations({ finding, pair }: NearMatch): boolean {
  return (
    finding.verdict === 'parameterizable' &&
    pair.every(({ file }) => LOCALE_FOLDER.test(file)) &&
    areOfTwoLanguages(pair) &&
    (finding.parameters ?? []).every(isText)
  );
}
