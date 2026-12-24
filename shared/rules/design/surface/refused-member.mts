import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import { listSites, siteText } from '../design-index.mts';
import { present } from '../../../near-duplicates/tree/nodes.mts';
import type { Finding } from '../../../values/findings.mts';
import type {
  DesignCallable,
  DesignFinding,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.refusedMember;
const INTERFACE = 'interface';
const MIN_REFUSALS = 2;

type Family = { readonly type: DesignType; readonly below: readonly DesignType[] };

function ancestors(type: DesignType, index: DesignIndex): Set<string> {
  const found = new Set(type.supertypes);
  for (const parent of found) {
    for (const above of index.type(parent)?.supertypes ?? []) {
      found.add(above);
    }
  }
  return found;
}

function parameterTypes({ params = [] }: DesignCallable): string {
  return params.map(({ type }) => type).join(', ');
}

function named(members: readonly DesignCallable[], name: string): DesignCallable[] {
  return members.filter((member) => member.name === name);
}

function answers(member: DesignCallable, declared: DesignCallable, index: DesignIndex): boolean {
  if (parameterTypes(member) === parameterTypes(declared)) {
    return true;
  }
  const overloads = [declared.owner, member.owner].map(
    (owner) => named(index.members(present(owner)), declared.name).length,
  );
  const arity = (member.params ?? []).length;
  return overloads.every((count) => count === 1) && arity <= (declared.params ?? []).length;
}

function isOverridden(member: DesignCallable, below: readonly DesignType[], index: DesignIndex) {
  return below.some(({ id }) => named(index.members(id), member.name).length > 0);
}

function refusing(declared: DesignCallable, types: readonly Family[], index: DesignIndex) {
  return types.flatMap(({ type, below }) => {
    const member = named(index.members(type.id), declared.name).find(
      (candidate) => candidate.refuses === true && answers(candidate, declared, index),
    );
    const counts =
      member !== undefined && index.isProduction(member) && !isOverridden(member, below, index);
    return counts ? [member] : [];
  });
}

function families(contract: DesignType, index: DesignIndex): Family[] {
  const implementers = index.types
    .filter(({ kind }) => kind !== INTERFACE)
    .filter((type) => ancestors(type, index).has(contract.id));
  return implementers.map((type) => ({
    type,
    below: implementers.filter((other) => ancestors(other, index).has(type.id)),
  }));
}

function contracts(index: DesignIndex): DesignType[] {
  const extended = new Set(
    index.types
      .filter(({ kind }) => kind === INTERFACE)
      .flatMap((type) => [...ancestors(type, index)]),
  );
  return index.types.filter(({ id, kind }) => kind === INTERFACE || extended.has(id));
}

export function refusedMemberFindings(index: DesignIndex, finding: DesignFinding): Finding[] {
  return contracts(index).flatMap((contract) => {
    const types = families(contract, index);
    return index.members(contract.id).flatMap((declared) => {
      const members = refusing(declared, types, index);
      return members.length < MIN_REFUSALS
        ? []
        : finding({
            rule: RULE,
            path: contract.file,
            identity: `${contract.id}.${declared.name}(${parameterTypes(declared)})`,
            line: contract.line,
            message: [
              `${String(members.length)} implementations of ${contract.name} only refuse \`${declared.name}\`:`,
              `${listSites(members.map((member) => siteText(member, index)))}.`,
              `${contract.name} is wider than what they can do; move \`${declared.name}\` to an interface`,
              'that only the implementations able to answer it declare.',
            ].join(' '),
          });
    });
  });
}
