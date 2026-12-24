export type Random = {
  readonly below: (limit: number) => number;
  readonly chance: (share: number) => boolean;
  readonly pick: <T>(items: readonly T[]) => T | undefined;
};

const MODULUS = 2_147_483_647;
const MULTIPLIER = 48_271;

export function randomFrom(seed: number): Random {
  let state = (seed % (MODULUS - 1)) + 1;
  function next(): number {
    state = (state * MULTIPLIER) % MODULUS;
    return state / MODULUS;
  }
  function below(limit: number): number {
    return Math.floor(next() * limit);
  }
  next();
  return {
    below,
    chance: (share) => next() < share,
    pick: (items) => items[below(items.length)],
  };
}
