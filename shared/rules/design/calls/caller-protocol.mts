import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import { listSites, siteText } from '../design-index.mts';
import { receiverCalls } from './receiver-calls.mts';
import { appendAll } from '../../../lists/lists.mts';
import type { Finding } from '../../../values/findings.mts';
import type {
  DesignCallable,
  DesignCallEntry,
  DesignFinding,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';

type Sequence = {
  readonly owner: DesignType;
  readonly sequence: string[];
  readonly callable: DesignCallable;
};
type Protocol = {
  readonly owner: DesignType;
  readonly sequence: string[];
  readonly callers: Map<string, DesignCallable>;
};

const RULE = DESIGN_RULE_IDS.callerProtocol;
const MIN_STEPS = 3;
const MAX_STEPS = 8;
const MIN_CALLERS = 3;
const MIN_MODULES = 2;
const PROTOCOL_KINDS = new Set(['class', 'interface']);

function stepsOf({ owner, calls }: DesignCallEntry): string[] {
  if (calls.some(({ member }) => member.returns === owner.id)) {
    return [];
  }
  return calls.map(({ member }) => member.name);
}

function slices(steps: readonly string[]): string[][] {
  const kept = steps.filter((step, at) => step !== steps[at - 1]).slice(0, MAX_STEPS);
  return kept.flatMap((_, from) =>
    kept
      .map((__, to) => kept.slice(from, to + 1))
      .filter((found) => new Set(found).size >= MIN_STEPS),
  );
}

function subsequences(steps: readonly string[]): string[][] {
  const found: string[][] = [[]];
  for (const step of [...new Set(steps)].slice(0, MAX_STEPS)) {
    appendAll(
      found,
      found.map((sequence) => [...sequence, step]),
    );
  }
  return found.filter((sequence) => sequence.length >= MIN_STEPS);
}

function sequencesOf(entry: DesignCallEntry): string[][] {
  const inOneRun = entry.calls.some(({ run }) => run !== undefined);
  return inOneRun ? slices(stepsOf(entry)) : subsequences(stepsOf(entry));
}

function isProtocolOwner(
  entry: DesignCallEntry,
  callable: DesignCallable,
  index: DesignIndex,
): boolean {
  return (
    PROTOCOL_KINDS.has(entry.owner.kind) &&
    entry.owner.file !== callable.file &&
    !index.isPublished(entry.owner)
  );
}

function callerSequences(callable: DesignCallable, index: DesignIndex): Sequence[] {
  return receiverCalls(callable, index)
    .filter((entry) => isProtocolOwner(entry, callable, index))
    .flatMap((entry) =>
      sequencesOf(entry).map((sequence) => ({ owner: entry.owner, sequence, callable })),
    );
}

function sequenceCallers(index: DesignIndex): Protocol[] {
  const callers = new Map<string, Protocol>();
  for (const { owner, sequence, callable } of index.callables.flatMap((item) =>
    callerSequences(item, index),
  )) {
    const key = `${owner.id}\0${sequence.join('\0')}`;
    const known: Protocol = callers.get(key) ?? { owner, sequence, callers: new Map() };
    known.callers.set(callable.id, callable);
    callers.set(key, known);
  }
  return [...callers.values()];
}

function isSubsequence(shorter: readonly string[], longer: readonly string[]): boolean {
  const end = shorter.reduce((from, step) => {
    const at = from === -1 ? -1 : longer.indexOf(step, from);
    return at === -1 ? -1 : at + 1;
  }, 0);
  return end !== -1;
}

function repeatedProtocols(index: DesignIndex): Protocol[] {
  const candidates = sequenceCallers(index)
    .filter(({ callers }) => callers.size >= MIN_CALLERS)
    .filter(
      ({ callers }) => new Set([...callers.values()].map(({ file }) => file)).size >= MIN_MODULES,
    )
    .toSorted(
      (left, right) =>
        right.sequence.length - left.sequence.length || right.callers.size - left.callers.size,
    );
  const accepted: Protocol[] = [];
  for (const candidate of candidates) {
    const covered = accepted.some(
      ({ owner, sequence, callers }) =>
        owner.id === candidate.owner.id &&
        isSubsequence(candidate.sequence, sequence) &&
        [...candidate.callers.keys()].every((id) => callers.has(id)),
    );
    if (!covered) {
      accepted.push(candidate);
    }
  }
  return accepted;
}

function protocolMessage(
  { owner, sequence }: Protocol,
  sites: readonly DesignCallable[],
  index: DesignIndex,
): string {
  const listed = listSites(sites.map((callable) => siteText(callable, index)));
  const repeat = `${String(sites.length)} callers repeat the same steps on ${owner.name}`;
  const fix = `Give ${owner.name} one operation that does these steps, so callers cannot get the order`;
  return `${repeat}: ${sequence.join(' -> ')} (${listed}). ${fix} or the cleanup wrong.`;
}

export function repeatedProtocolFindings(index: DesignIndex, finding: DesignFinding): Finding[] {
  return repeatedProtocols(index).flatMap((protocol) => {
    const sites = [...protocol.callers.values()].toSorted(
      (left, right) => left.file.localeCompare(right.file) || left.line - right.line,
    );
    return finding({
      rule: RULE,
      path: protocol.owner.file,
      identity: `${protocol.owner.id}|${protocol.sequence.join('>')}`,
      line: protocol.owner.line,
      message: protocolMessage(protocol, sites, index),
    });
  });
}
