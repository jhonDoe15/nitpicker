import { memoized, once } from '../../../values/caching/memoized.mts';
import type { ReuseDefinition } from '../../facts/typed/reuse-module-types.mts';
import {
  bagOf,
  neutralToken,
  ownWords,
  tokenWords,
  type Bag,
  type TokenWords,
} from './member-keys.mts';

type Worded = { readonly words: ReadonlySet<string>; readonly definition: ReuseDefinition };
type Body = {
  readonly tokens: readonly TokenWords[];
  readonly counted: () => ReadonlyMap<TokenWords, number>;
};
type BodyOf = (definition: ReuseDefinition) => Body;
type Own = { readonly words: ReadonlySet<string>; readonly key: string };
type OwnOf = (member: Worded, other: Worded) => Own;
export type MemberReading = { readonly bodyOf: BodyOf; readonly ownOf: OwnOf };
type Bags = (member: Worded, other: Worded) => Bag;

function ownReader(): OwnOf {
  const against = memoized((words: ReadonlySet<string>) =>
    memoized((other: ReadonlySet<string>): Own => {
      const own = ownWords(words, other);
      return { words: own, key: [...own].join('-') };
    }),
  );
  return (member, other) => against(member.words)(other.words);
}

function countsOf(tokens: readonly TokenWords[]): Map<TokenWords, number> {
  const counts = new Map<TokenWords, number>();
  for (const token of tokens) {
    counts.set(token, (counts.get(token) ?? 0) + 1);
  }
  return counts;
}

function bodyReader(): BodyOf {
  const wordsOf = memoized(tokenWords);
  return memoized(({ tokens }) => {
    const read = tokens.map(wordsOf);
    return { tokens: read, counted: once(() => countsOf(read)) };
  });
}

/** What is read of each definition and of each two paths, once for all the groups they are compared in. */
export function memberReading(): MemberReading {
  return { bodyOf: bodyReader(), ownOf: ownReader() };
}

export function neutralBags({ bodyOf, ownOf }: MemberReading): Bags {
  const known = memoized((_member: Worded) => new Map<string, Bag>());
  return (member, other) => {
    const { words: own, key } = ownOf(member, other);
    const byOwn = known(member);
    const cached = byOwn.get(key);
    if (cached !== undefined) {
      return cached;
    }
    const counted = [...bodyOf(member.definition).counted()];
    const bag = bagOf(counted.map(([token, count]) => [neutralToken(token, own), count]));
    byOwn.set(key, bag);
    return bag;
  };
}
