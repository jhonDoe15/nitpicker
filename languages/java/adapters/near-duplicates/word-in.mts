import { escapeRegExp } from '../../../../shared/paths/glob.mts';

export function wordIn(name: string, texts: readonly string[], before: RegExp): boolean {
  const word = new RegExp(`${before.source}${escapeRegExp(name)}(?![\\w$])`, 'u');
  return texts.some((text) => word.test(text));
}
