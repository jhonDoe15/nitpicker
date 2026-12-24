export type Random = {
  readonly below: (limit: number) => number;
  readonly chance: (share: number) => boolean;
  readonly pick: <T>(items: readonly T[]) => T;
};

const MODULUS = 2_147_483_647;
const MULTIPLIER = 48_271;

export function randomFrom(seed: number): Random {
  let state = (seed % (MODULUS - 1)) + 1;
  const next = () => {
    state = (state * MULTIPLIER) % MODULUS;
    return state / MODULUS;
  };
  next();
  const below = (limit: number) => Math.floor(next() * limit);
  return {
    below,
    chance: (share) => next() < share,
    pick: <T,>(items: readonly T[]) => items[below(items.length)] as T,
  };
}
