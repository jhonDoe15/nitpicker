import { execFileSync } from 'node:child_process';

const MULBERRY_INCREMENT = 0x6d2b79f5;
const MULBERRY_FIRST_SHIFT = 15;
const MULBERRY_SECOND_SHIFT = 7;
const MULBERRY_SECOND_MIXER = 61;
const MULBERRY_LAST_SHIFT = 14;
const UINT32_RANGE = 4_294_967_296;
const LISTING_BUFFER_BYTES = 268_435_456;
const LISTING_TIMEOUT_MS = 60_000;
const HERMETIC_GIT = {
  ...process.env,
  GIT_CONFIG_GLOBAL: '/dev/null',
  GIT_CONFIG_NOSYSTEM: '1',
};

/** A seeded mulberry32 generator: each call returns the next number in [0, 1), the same for a seed. */
export function random(seed: number): () => number {
  let state = seed;
  return function next(): number {
    state = (state + MULBERRY_INCREMENT) | 0;
    let value = Math.imul(state ^ (state >>> MULBERRY_FIRST_SHIFT), 1 | state);
    value =
      (value +
        Math.imul(value ^ (value >>> MULBERRY_SECOND_SHIFT), MULBERRY_SECOND_MIXER | value)) ^
      value;
    return ((value ^ (value >>> MULBERRY_LAST_SHIFT)) >>> 0) / UINT32_RANGE;
  };
}

/** Every file of the checkout at `root`: tracked files and untracked ones that are not ignored. */
export function tracked(root: string): string[] {
  return execFileSync('git', ['ls-files', '--cached', '--others', '--exclude-standard'], {
    cwd: root,
    encoding: 'utf8',
    env: HERMETIC_GIT,
    maxBuffer: LISTING_BUFFER_BYTES,
    timeout: LISTING_TIMEOUT_MS,
  })
    .split('\n')
    .filter(Boolean);
}
