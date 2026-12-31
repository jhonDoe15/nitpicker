import { fieldOf, optionalText, textsOf } from '../../../../../shared/values/readers.mts';
import { optionValue } from '../../javac/javac-options.mts';

type Level = { readonly release?: string; readonly source?: string };

export function levelOf(plan: unknown): Level {
  const given = textsOf(fieldOf(plan, 'projectArguments'));
  const release = optionalText(fieldOf(plan, 'release')) ?? optionValue(given, ['--release']);
  const source =
    optionValue(given, ['-source', '--source']) ?? optionalText(fieldOf(plan, 'source'));
  return {
    ...(release === undefined ? {} : { release }),
    ...(source === undefined ? {} : { source }),
  };
}

export function levelArguments(plan: Level): string[] {
  if (plan.release !== undefined && /^\d+$/u.test(plan.release)) {
    return ['--release', plan.release];
  }
  return plan.source === undefined ? [] : ['--source', plan.source];
}
