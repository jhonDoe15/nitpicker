import { groupedCalls } from '../receiver-calls.mts';
import type {
  DesignCall,
  DesignCallable,
  DesignCallEntry,
  DesignIndex,
} from '../../typed/design-types.mts';

const SETTER = /^(?:set|Set)[A-Z_]/u;

function placeOf({ statement = '' }: DesignCall): { list: string; at: number } {
  const separator = statement.indexOf(':');
  return { list: statement.slice(0, separator), at: Number(statement.slice(separator + 1)) };
}

function runsOf(calls: readonly DesignCall[]): Map<DesignCall, string> {
  const runs = new Map<DesignCall, string>();
  const last = new Map<string, { readonly at: number; readonly run: string }>();
  for (const call of calls) {
    if (call.run !== undefined) {
      runs.set(call, call.run);
    } else if (call.statement !== undefined) {
      const { list, at } = placeOf(call);
      const key = `${String(call.receiver)}\0${list}`;
      const before = last.get(key);
      const run = before?.at === at - 1 ? before.run : call.statement;
      runs.set(call, run);
      last.set(key, { at, run });
    }
  }
  return runs;
}

function isStep({ statement, member }: DesignCallEntry['calls'][number]): boolean {
  return statement === undefined || !SETTER.test(member.name);
}

export function stepRuns(callable: DesignCallable, index: DesignIndex): DesignCallEntry[] {
  const runs = runsOf(callable.calls ?? []);
  const calls = (callable.calls ?? []).flatMap((call) => {
    const run = runs.get(call);
    return run === undefined ? [] : [{ ...call, run }];
  });
  return groupedCalls({ ...callable, calls }, index, ({ receiver, owner, call }) =>
    [receiver, owner.id, call.run].join('\0'),
  ).map((entry) => ({ ...entry, calls: entry.calls.filter((call) => isStep(call)) }));
}
