import type TypeScript from 'typescript';
import { placesOf } from './creation-sites.mts';
import { holdersOf } from './value-paths.mts';

function makersOf(
  program: TypeScript.Program,
  maker: TypeScript.Node,
): readonly TypeScript.Node[] | undefined {
  const places = placesOf(program, maker);
  if (places === undefined) {
    return undefined;
  }
  const { creations, subclasses } = places;
  const held = creations
    .map((creation) => holdersOf(creation, program.getTypeChecker()))
    .filter((holders) => holders !== undefined);
  return held.length < creations.length ? undefined : [...subclasses, ...held.flat()];
}

export function isMadePerOperation(program: TypeScript.Program, owner: TypeScript.Node): boolean {
  const makers = new Set([owner]);
  for (const maker of makers) {
    const next = makersOf(program, maker);
    if (next === undefined) {
      return false;
    }
    for (const each of next) {
      makers.add(each);
    }
  }
  return true;
}
