if (x._tag == 'A') {}
if (`A` !== x._tag) {}
if (x?._tag === 'A') {}
if (x['_tag'] === 'A') {}
if (x._tag === 1) {}
Effect.catchAll(p, function (e) { return e._tag === 'A'; });
Effect.catchSome(p, (e) => (e._tag === 'A' ? Option.some(x) : Option.none()));
Effect.catchAllDefect(p, (e) => { switch (e._tag) {} });
Effect.catchAll((e) => inner(() => e._tag === 'B'));
Effect.mapError((e) => e._tag === 'A');
const o = { _tag: 'A', '_tag': 'B' };
const p2 = { ["_tag"]: 'A' };
Match.type().pipe(Match.when([{ _tag: 'A' }], f));
foo(Match.when, { _tag: 'X' });
const q = { _tag: `T` };
const r = { get _tag() { return 'A'; } };
