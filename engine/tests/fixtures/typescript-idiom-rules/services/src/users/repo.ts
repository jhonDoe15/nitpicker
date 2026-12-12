import { Context, Effect, Layer } from 'effect';
export class UserRepo extends Context.Tag('UserRepo')<UserRepo, { find: () => Effect.Effect<void> }>() {}
export const makeUserRepo = Effect.succeed({ find: () => Effect.void });
export const UserRepoLive = Layer.effect(UserRepo, makeUserRepo);
export const makeId = () => crypto.randomUUID();