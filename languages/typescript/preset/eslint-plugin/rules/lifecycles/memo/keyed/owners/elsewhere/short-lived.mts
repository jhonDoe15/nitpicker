import type TypeScript from 'typescript';
import { creationsOf } from './creation-sites.mts';
import { holdersOf } from './value-paths.mts';

export function isMadePerOperation(program: TypeScript.Program, owner: TypeScript.Node): boolean {
  const makers = new Set([owner]);
  for (const maker of makers) {
    const creations = creationsOf(program, maker) ?? [];
    const held = creations.map(holdersOf).filter((holders) => holders !== undefined);
    if (creations.length === 0 || held.length < creations.length) {
      return false;
    }
    for (const holder of held.flat()) {
      makers.add(holder);
    }
  }
  return true;
}
