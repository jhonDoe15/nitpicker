import type { Z3 } from '../typed/solver-types.mts';

export const solverContext = loadOnce<Z3>(async () => {
  const { init } = await import('z3-solver');
  const { Context } = await init();
  return Context('nitpicker-logic');
});

/**
 * Runs solver work one call at a time, in the order asked. Z3 is not thread safe: a check runs on
 * its own thread, and building the terms of another question on the same module meanwhile corrupts
 * its memory. Every caller that builds terms and checks them goes through here.
 */
export const inTurn = oneAtATime();

function oneAtATime(): <Result>(work: () => Promise<Result>) => Promise<Result> {
  const queue: { last: Promise<undefined> } = { last: Promise.resolve(undefined) };
  return async (work) => {
    const earlier = queue.last;
    const turn = Promise.withResolvers<undefined>();
    queue.last = turn.promise;
    await earlier;
    try {
      return await work();
    } finally {
      turn.resolve(undefined);
    }
  };
}

function loadOnce<Loaded>(load: () => Promise<Loaded>): () => Promise<Loaded> {
  const loaded: Promise<Loaded>[] = [];
  return () => {
    const [existing] = loaded;
    if (existing !== undefined) {
      return existing;
    }
    const started = load();
    loaded.push(started);
    return started;
  };
}
