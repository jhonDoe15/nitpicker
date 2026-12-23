import { DESIGN_RULE_IDS } from '../../../project-rules/design/design-rules.mts';
import { listSites, siteText } from '../design-index.mts';
import type { Finding } from '../../../values/findings.mts';
import type {
  DesignCallable,
  DesignFinding,
  DesignIndex,
  DesignType,
} from '../typed/design-types.mts';

const RULE = DESIGN_RULE_IDS.refusedMember;
const MIN_REFUSALS = 2;

function implementsType(type: DesignType, id: string, index: DesignIndex): boolean {
  const seen = new Set<string>();
  const pending = [...(type.supertypes ?? [])];
  for (const parent of pending) {
    if (parent === id) {
      return true;
    }
    if (!seen.has(parent)) {
      seen.add(parent);
      pending.push(...(index.type(parent)?.supertypes ?? []));
    }
  }
  return false;
}

function signature({ name, params = [] }: DesignCallable): string {
  return `${name}/${String(params.length)}`;
}

function refusals(contract: DesignType, index: DesignIndex): Map<string, DesignCallable[]> {
  const declared = new Set(index.members(contract.id).map(signature));
  const bySignature = new Map<string, DesignCallable[]>();
  const implementers = index.types.filter(
    (type) => type.kind !== 'interface' && implementsType(type, contract.id, index),
  );
  for (const member of implementers.flatMap(({ id }) => index.members(id))) {
    const key = signature(member);
    if (member.refuses === true && declared.has(key) && index.isProduction(member)) {
      bySignature.set(key, [...(bySignature.get(key) ?? []), member]);
    }
  }
  return bySignature;
}

export function refusedMemberFindings(index: DesignIndex, finding: DesignFinding): Finding[] {
  return index.types
    .filter(({ kind }) => kind === 'interface')
    .flatMap((contract) =>
      [...refusals(contract, index)]
        .filter(([, members]) => members.length >= MIN_REFUSALS)
        .flatMap(([key, members]) => {
          const [name = key] = key.split('/');
          return finding({
            rule: RULE,
            path: contract.file,
            identity: `${contract.id}.${key}`,
            line: contract.line,
            message: [
              `${String(members.length)} implementations of ${contract.name} only refuse \`${name}\`:`,
              `${listSites(members.map((member) => siteText(member, index)))}.`,
              `${contract.name} is wider than what they can do; move \`${name}\` to an interface`,
              'that only the implementations able to answer it declare.',
            ].join(' '),
          });
        }),
    );
}
