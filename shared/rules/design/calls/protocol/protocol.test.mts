import { describe, expect, it } from 'vitest';
import { designFacts, designRun, fn, owner, summaries } from '../../test-support/design-facts.mts';
import { byText } from '../../../../text-order/by-text.mts';
import type { DesignCallable } from '../../typed/design-types.mts';

type CallSpec = {
  readonly target: string;
  readonly receiver?: string;
  readonly cleanup?: true;
  readonly branch?: readonly string[];
  readonly statement?: string | undefined;
  readonly run?: string;
};

const session = owner('src/db/session.ts', 'Session');
const begin = fn(session, 'begin');
const write = fn(session, 'write');
const commit = fn(session, 'commit');
const rollback = fn(session, 'rollback');
const setName = fn(session, 'setName');
const setOwner = fn(session, 'set_owner');
const set = fn(session, 'set');
const setLimit = fn(session, 'SetLimit');
const steps = [begin, write, commit, rollback, setName, setOwner, setLimit, set];
const setters = [setName, setOwner, setLimit].map(({ id }) => ({ target: id }));

function caller(file: string, name: string, calls: readonly CallSpec[]): DesignCallable {
  return fn(owner(file), name, {
    calls: calls.map((call, at) => ({
      receiver: 's',
      line: at + 3,
      statement: `0:${String(at)}`,
      ...call,
    })),
  });
}

function sessionUsers(callers: readonly DesignCallable[]) {
  return designFacts({
    types: [session, ...callers.map(({ file }) => owner(file))],
    callables: [...steps, ...callers],
  });
}

const sequence = [{ target: begin.id }, { target: write.id }, { target: commit.id }];

describe('caller-protocol', () => {
  it('reports steps that three callers in two modules repeat on one class', () => {
    const facts = sessionUsers([
      caller('src/a/save.ts', 'save', sequence),
      caller('src/a/update.ts', 'update', [...sequence, { target: write.id }]),
      caller('src/b/import.ts', 'load', [
        { target: begin.id },
        { target: write.id },
        { target: write.id },
        { target: commit.id },
      ]),
    ]);
    const findings = designRun(facts, 'caller-protocol');
    expect(summaries(findings)).toEqual([
      {
        rule: 'caller-protocol',
        path: 'src/db/session.ts',
        identity: 'src/db/session.ts#Session|begin>write>commit',
        classification: 'descriptive',
        line: 1,
      },
    ]);
  });

  it('reports the longest repeated steps once and keeps a sequence in another order', () => {
    const long = [begin, write, rollback, commit].map(({ id }) => ({ target: id }));
    const reversed = [commit, write, begin].map(({ id }) => ({ target: id }));
    const facts = sessionUsers([
      caller('src/a/one.ts', 'one', long),
      caller('src/a/two.ts', 'two', long),
      caller('src/b/three.ts', 'three', long),
      caller('src/c/four.ts', 'four', reversed),
      caller('src/c/five.ts', 'five', reversed),
      caller('src/d/six.ts', 'six', reversed),
    ]);
    const identities = designRun(facts, 'caller-protocol').map(({ identity }) => identity);
    expect(identities.toSorted(byText)).toEqual([
      'src/db/session.ts#Session|begin>write>rollback>commit',
      'src/db/session.ts#Session|commit>write>begin',
    ]);
  });

  it('keeps shorter steps that more callers repeat than the longer ones', () => {
    const long = [begin, write, commit, rollback].map(({ id }) => ({ target: id }));
    const facts = sessionUsers([
      caller('src/a/one.ts', 'one', long),
      caller('src/a/two.ts', 'two', long),
      caller('src/b/three.ts', 'three', long),
      caller('src/c/four.ts', 'four', sequence),
    ]);
    const identities = designRun(facts, 'caller-protocol').map(({ identity }) => identity);
    expect(identities.toSorted(byText)).toEqual([
      'src/db/session.ts#Session|begin>write>commit',
      'src/db/session.ts#Session|begin>write>commit>rollback',
    ]);
  });

  const threeTimes = (calls: readonly CallSpec[]) =>
    sessionUsers([
      caller('src/a/save.ts', 'save', calls),
      caller('src/a/update.ts', 'update', calls),
      caller('src/b/import.ts', 'load', calls),
    ]);

  it.each<[string, readonly CallSpec[]]>([
    ['steps whose results are used', sequence.map((call) => ({ ...call, statement: undefined }))],
    [
      'steps with another statement in between',
      sequence.map((call, at) => ({ ...call, statement: `0:${String(at * 2)}` })),
    ],
    [
      'steps in different blocks',
      sequence.map((call, at) => ({ ...call, statement: `${String(at)}:${String(at)}` })),
    ],
    ['plain setters', setters],
  ])('passes %s', (_, calls) => {
    expect(designRun(threeTimes(calls), 'caller-protocol')).toEqual([]);
  });

  it.each<[string, readonly CallSpec[], string]>([
    [
      'steps around a setter',
      [{ target: begin.id }, { target: write.id }, { target: setName.id }, { target: commit.id }],
      'begin>write>commit',
    ],
    [
      'a keyed write named set',
      [begin, set, commit].map(({ id }) => ({ target: id })),
      'begin>set>commit',
    ],
    [
      'the run an adapter names itself, setters included',
      [begin, setName, commit].map(({ id }) => ({ target: id, run: '4', statement: undefined })),
      'begin>setName>commit',
    ],
  ])('reports %s', (_, calls, shown) => {
    const identities = designRun(threeTimes(calls), 'caller-protocol').map(
      ({ identity }) => identity,
    );
    expect(identities).toEqual([`src/db/session.ts#Session|${shown}`]);
  });

  it('passes steps on a class on the public surface of a published package', () => {
    const facts = sessionUsers([
      caller('src/a/save.ts', 'save', sequence),
      caller('src/a/update.ts', 'update', sequence),
      caller('src/b/import.ts', 'load', sequence),
    ]);
    const types = facts.types.map((type) =>
      type.id === session.id ? { ...type, published: true } : type,
    );
    expect(designRun({ ...facts, types }, 'caller-protocol')).toEqual([]);
  });

  it('passes steps two callers share, and a builder that returns itself', () => {
    const builder = owner('src/db/query.ts', 'Query');
    const chained = ['select', 'where', 'limit'].map((name) =>
      fn(builder, name, { returns: builder.id }),
    );
    const calls = chained.map(({ id }) => ({ target: id }));
    const facts = designFacts({
      types: [session, builder, owner('src/a/save.ts'), owner('src/b/x.ts'), owner('src/c/y.ts')],
      callables: [
        ...steps,
        ...chained,
        caller('src/a/save.ts', 'save', [...sequence, ...calls]),
        caller('src/b/x.ts', 'x', [...sequence, ...calls]),
        caller('src/c/y.ts', 'y', calls),
      ],
    });
    expect(designRun(facts, 'caller-protocol')).toEqual([]);
  });

  const contract = {
    type: 'Session',
    open: ['begin'],
    close: ['commit', 'rollback'],
    steps: ['write'],
  };

  it.each<[string, readonly CallSpec[], string[]]>([
    ['no close on every exit', sequence, ['src/a/save.ts#save|s|unclosed:begin']],
    [
      'a step before open',
      [{ target: write.id }, { target: begin.id }, { target: commit.id, cleanup: true }],
      ['src/a/save.ts#save|s|early:write'],
    ],
    ['no open call', [{ target: write.id }, { target: commit.id, cleanup: true }], []],
    [
      'a step on the other arm of the same conditional',
      [
        { target: write.id, branch: ['0:then'] },
        { target: begin.id, branch: ['0:else'] },
        { target: commit.id, cleanup: true },
      ],
      [],
    ],
    [
      'a step on an arm of another conditional',
      [
        { target: write.id, branch: ['0:then'] },
        { target: begin.id, branch: ['1:else'] },
        { target: commit.id, cleanup: true },
      ],
      ['src/a/save.ts#save|s|early:write'],
    ],
    ['a receiver kept in a field', [{ target: begin.id, receiver: 'this.session' }], []],
    [
      'a close in finally',
      [{ target: begin.id }, { target: write.id }, { target: rollback.id, cleanup: true }],
      [],
    ],
  ])('checks the protocols contract: %s', (_, calls, identities) => {
    const facts = sessionUsers([caller('src/a/save.ts', 'save', calls)]);
    const findings = designRun(facts, 'protocol-contract', { protocols: [contract] });
    expect(findings.map(({ identity, classification }) => [identity, classification])).toEqual(
      identities.map((identity) => [identity, 'enforceable']),
    );
    expect(designRun(facts, 'caller-protocol', { protocols: [contract] })).toEqual([]);
  });

  it('passes a function that opens the resource and returns it', () => {
    const opener = fn(owner('src/a/open.ts'), 'opened', {
      returns: session.id,
      calls: [{ target: begin.id, receiver: 's', line: 3 }],
    });
    const facts = sessionUsers([opener]);
    expect(designRun(facts, 'protocol-contract', { protocols: [contract] })).toEqual([]);
  });
});

describe('protocol-contract across a class hierarchy', () => {
  const resource = owner('src/io/resource.ts', 'Resource');
  const file = owner('src/io/file.ts', 'FileRes', { supertypes: [resource.id] });
  const conn = owner('src/db/conn.ts', 'Conn', { kind: 'interface' });
  const pg = owner('src/db/pg.ts', 'Pg', { supertypes: [conn.id] });
  const user = owner('src/a/use.ts');
  const open = fn(resource, 'open');
  const close = fn(resource, 'close');
  const fileClose = fn(file, 'close');
  const pgOpen = fn(pg, 'open');
  const protocols = [
    { type: 'Resource', open: ['open'], close: ['close'] },
    { type: 'Conn', open: ['open'], close: ['close'] },
  ];

  function run(calls: readonly CallSpec[]) {
    const use = fn(user, 'use', {
      calls: calls.map((call, index) => ({ receiver: 'f', line: 3 + index, ...call })),
    });
    const facts = designFacts({
      types: [resource, file, conn, pg, user],
      callables: [open, close, fileClose, pgOpen, use],
    });
    return designRun(facts, 'protocol-contract', { protocols }).map(({ identity }) => identity);
  }

  it.each<[string, readonly CallSpec[], string[]]>([
    [
      'an override that closes in finally',
      [{ target: open.id }, { target: fileClose.id, cleanup: true }],
      [],
    ],
    ['an override that never closes', [{ target: open.id }], ['src/a/use.ts#use|f|unclosed:open']],
    [
      'a subclass of a contract interface',
      [{ target: pgOpen.id }],
      ['src/a/use.ts#use|f|unclosed:open'],
    ],
  ])('matches the contract of a supertype: %s', (_, calls, identities) => {
    expect(run(calls)).toEqual(identities);
  });
});
