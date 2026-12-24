import type {
  DesignCallable,
  DesignCallEntry,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';

type Received = {
  readonly receiver: string;
  readonly owner: DesignType;
  readonly call: DesignCallEntry['calls'][number];
};

function receivedCall(
  call: NonNullable<DesignCallable['calls']>[number],
  index: DesignIndex,
): Received | undefined {
  const member = index.callable(call.target);
  const owner = member?.owner === undefined ? undefined : index.type(member.owner);
  return member !== undefined && call.receiver !== undefined && owner !== undefined
    ? { receiver: call.receiver, owner, call: { ...call, member, owner } }
    : undefined;
}

function groupedCalls(
  callable: DesignCallable,
  index: DesignIndex,
  keyOf: (received: Received) => string,
): DesignCallEntry[] {
  const groups = new Map<string, DesignCallEntry>();
  for (const call of callable.calls ?? []) {
    const received = receivedCall(call, index);
    if (received !== undefined) {
      const { receiver, owner } = received;
      const key = keyOf(received);
      const entry = groups.get(key) ?? { receiver, owner, calls: [] };
      entry.calls.push(received.call);
      groups.set(key, entry);
    }
  }
  return [...groups.values()];
}

export function receiverCalls(callable: DesignCallable, index: DesignIndex): DesignCallEntry[] {
  return groupedCalls(callable, index, ({ receiver, owner, call }) =>
    [receiver, owner.id, call.run].join('\0'),
  );
}

export function receiverValueCalls(
  callable: DesignCallable,
  index: DesignIndex,
): DesignCallEntry[] {
  return groupedCalls(callable, index, ({ receiver }) => receiver);
}

export function lineage(index: DesignIndex, type: DesignType): DesignType[] {
  const found = [type];
  const seen = new Set([type.id]);
  for (const current of found) {
    const parents = (current.supertypes ?? [])
      .filter((id) => !seen.has(id))
      .map((id) => index.type(id))
      .filter((parent) => parent !== undefined);
    for (const parent of parents) {
      seen.add(parent.id);
      found.push(parent);
    }
  }
  return found;
}
