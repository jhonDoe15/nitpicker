import type TypeScript from 'typescript';
import { creationsOf } from './creation-sites.mts';
import { holdersOf } from './value-paths.mts';

export function isMadePerOperation(program: TypeScript.Program, owner: TypeScript.Node): boolean {
  const makers = new Set([owner]);
  for (const maker of makers) {
    const held = creationsOf(program, maker)?.map(holdersOf);
    if (held === undefined || held.includes(undefined)) {
      return false;
    }
    for (const holder of held.flatMap((holders) => holders ?? [])) {
      makers.add(holder);
    }
  }
  return true;
}
