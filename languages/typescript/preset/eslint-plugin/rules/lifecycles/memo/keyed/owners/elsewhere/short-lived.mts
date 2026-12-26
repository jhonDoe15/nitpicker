import type TypeScript from 'typescript';
import { holdsForAll } from '../../../../../analysis/ancestry/holds-for-all.mts';
import { placesOf } from './creation-sites.mts';
import { holdersOf } from './paths/value-paths.mts';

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
  return holdsForAll(owner, (maker) => makersOf(program, maker));
}
