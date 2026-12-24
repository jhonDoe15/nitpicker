import path from 'node:path';
import type { FindingAnchor } from '../../finding-parts.mts';

type Member = {
  readonly file: string;
  readonly name: string;
  readonly member: string;
  readonly value?: string;
};

function movedName({ file, name }: Member): string {
  return name === 'default' ? `default:${path.posix.basename(file)}` : name;
}

/** Pairs a finding on a function's parameter or field with an old one when only one of the two names changed. */
export function memberAnchor(found: Member): FindingAnchor {
  const { name, member, value = '' } = found;
  return {
    key: `member:${member}:${value}`,
    otherKeys: [`function:${name}:${value}`],
    moveKey: `${movedName(found)}.${member}:${value}`,
  };
}
