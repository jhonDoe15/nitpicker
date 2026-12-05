import { fieldOf, optionalText } from '../../../../../shared/values/readers.mts';

type Level = { readonly release?: string; readonly source?: string };

export function levelOf(plan: unknown): Level {
  const release = optionalText(fieldOf(plan, 'release'));
  const source = optionalText(fieldOf(plan, 'source'));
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
