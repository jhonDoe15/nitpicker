import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import type { Finding } from '../../../values/findings.mts';
import type {
  DesignCallable,
  DesignFinding,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';
import { plainForward, sameContract } from './forwarding-chain.mts';

const RULE = DESIGN_RULE_IDS.passThroughModule;
const MIN_MEMBERS = 3;

const REPOSITORY = /(Repository|Repo|Dao)$/i;
const WEB_EDGE = /(Controller|Resource|Resolver)(\.\w+)?$/i;

type Hop = { readonly target: DesignCallable; readonly receiver: string | undefined };
type Wrapper = { readonly type: DesignType; readonly members: readonly DesignCallable[] };

function isUnmarked({ adorned, published, supertypes }: DesignType): boolean {
  return adorned !== true && published !== true && (supertypes ?? []).length === 0;
}

function isWrapperShape(type: DesignType, index: DesignIndex): boolean {
  return (
    (type.kind === 'class' || type.kind === 'module') &&
    isUnmarked(type) &&
    (type.fields ?? []).every((field) => field.private === true) &&
    index.isProduction(type)
  );
}

function isShared({ exported, packaged }: DesignCallable): boolean {
  return exported || packaged === true;
}

function isReachedLike(target: DesignCallable, member: DesignCallable): boolean {
  return target.exported || (target.packaged === true && !member.exported);
}

function receiverOf(member: DesignCallable, target: string): string | undefined {
  return member.calls?.find((call) => call.target === target)?.receiver;
}

function hopOf(member: DesignCallable, index: DesignIndex): Hop | undefined {
  const forward = plainForward(member);
  if (forward === undefined) {
    return undefined;
  }
  const target = index.callable(forward.target);
  const answered = { ...forward, returned: forward.returned || member.returns === 'void' };
  return target !== undefined &&
    isReachedLike(target, member) &&
    target.generics === member.generics &&
    sameContract(member, answered, target)
    ? { target, receiver: receiverOf(member, forward.target) }
    : undefined;
}

function holds(type: DesignType, collaborator: DesignType, hops: readonly Hop[]): boolean {
  const receivers = new Set(hops.map(({ receiver }) => receiver));
  const [receiver] = receivers;
  if (collaborator.kind === 'module') {
    return receiver === undefined && receivers.size === 1;
  }
  return type.kind === 'class' && receivers.size === 1 && receiver?.startsWith('this.') === true;
}

function collaboratorOf(
  type: DesignType,
  hops: readonly Hop[],
  index: DesignIndex,
): DesignType | undefined {
  const owners = new Set(hops.map(({ target }) => target.owner));
  const collaborator = index.type([...owners][0]);
  const isOther =
    owners.size === 1 &&
    collaborator !== undefined &&
    collaborator.file !== type.file &&
    index.isProduction(collaborator);
  return isOther && holds(type, collaborator, hops) ? collaborator : undefined;
}

function callersOf(ids: ReadonlySet<string>, wrapper: DesignType, index: DesignIndex) {
  return index.callables.filter(
    (caller) =>
      caller.file !== wrapper.file &&
      index.isProduction(caller) &&
      [...(caller.calls ?? []).map(({ target }) => target), ...(caller.references ?? [])].some(
        (target) => ids.has(target),
      ),
  );
}

function isGoneAround(
  { type }: Wrapper,
  collaborator: DesignType,
  { hops, index }: { readonly hops: readonly Hop[]; readonly index: DesignIndex },
): boolean {
  const forwarded = new Set(hops.map(({ target }) => target.id));
  return callersOf(forwarded, type, index).some(({ file }) => file !== collaborator.file);
}

function isNeeded(
  { type, members }: Wrapper,
  collaborator: DesignType,
  index: DesignIndex,
): boolean {
  const callers = callersOf(new Set(members.map(({ id }) => id)), type, index);
  if (type.kind === 'module') {
    return callers.length === 0;
  }
  return (
    REPOSITORY.test(collaborator.name) &&
    callers.some(({ owner, file }) => WEB_EDGE.test(index.type(owner)?.name ?? file))
  );
}

function kindOf(members: readonly DesignCallable[]): string {
  return members.every(({ exported }) => exported) ? 'public functions' : 'non-private methods';
}

function typeFindings(
  type: DesignType,
  { index, finding }: { readonly index: DesignIndex; readonly finding: DesignFinding },
): Finding[] {
  const members = index.members(type.id).filter(({ kind }) => kind !== 'constructor');
  if (members.length < MIN_MEMBERS || !members.every(isShared)) {
    return [];
  }
  const hops = members.flatMap((member) => hopOf(member, index) ?? []);
  const collaborator = hops.length < members.length ? undefined : collaboratorOf(type, hops, index);
  const wrapper = { type, members };
  if (
    collaborator === undefined ||
    !isGoneAround(wrapper, collaborator, { hops, index }) ||
    isNeeded(wrapper, collaborator, index)
  ) {
    return [];
  }
  return finding({
    rule: RULE,
    path: type.file,
    identity: type.id,
    symbol: type.name,
    line: type.line,
    message: [
      `${type.name} only forwards: each of its ${String(members.length)} ${kindOf(members)} passes`,
      `its parameters unchanged to ${collaborator.name} (${collaborator.file}) and returns the result,`,
      `and other code already calls ${collaborator.name} directly.`,
      `Use ${collaborator.name} where ${type.name} is used,`,
      `or give ${type.name} something to own (a policy, a type change, a narrower surface).`,
    ].join(' '),
  });
}

export function passThroughModuleFindings(index: DesignIndex, finding: DesignFinding): Finding[] {
  const extended = new Set(index.types.flatMap(({ supertypes = [] }) => supertypes));
  return index.types
    .filter((type) => isWrapperShape(type, index) && !extended.has(type.id))
    .flatMap((type) => typeFindings(type, { index, finding }));
}
