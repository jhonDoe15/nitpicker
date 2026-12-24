import { existsSync, readFileSync } from 'node:fs';
import { isForwarder } from '../../../guards/clones/forwarders.mts';
import { javaOutline, type JavaOutline } from '../../../guards/clones/members.mts';
import { projectFile } from '../../../../../shared/ingest/report-records.mts';
import { fieldOf, numberOr, textOf } from '../../../../../shared/values/readers.mts';

const projectFileOf: (root: string, file: string) => string | undefined = projectFile;

function forwardersAt({ types, members }: JavaOutline, line: number): number {
  const owner = types.findLastIndex((type) => type.start <= line && line <= type.brace);
  return members.filter(
    (member) => member.owner === owner && member.kind === 'method' && isForwarder(member),
  ).length;
}

export function forwarderCounts(): (entry: unknown, projectRoot: unknown) => object {
  const outlines = new Map<string, JavaOutline>();
  return (entry, projectRoot) => {
    const file = textOf(fieldOf(entry, 'file'));
    const methods = numberOr(fieldOf(entry, 'methods'), 0);
    const absolute =
      typeof projectRoot === 'string' && file.endsWith('.java')
        ? projectFileOf(projectRoot, file)
        : undefined;
    if (methods === 0 || absolute === undefined || !existsSync(absolute)) {
      return {};
    }
    const outline = outlines.get(absolute) ?? javaOutline(readFileSync(absolute, 'utf8'));
    outlines.set(absolute, outline);
    const line = numberOr(fieldOf(entry, 'start'), Number.NaN);
    return { methods: methods - forwardersAt(outline, line) };
  };
}

export function withoutForwarderLines(text: string): string {
  const forwarders = javaOutline(text).members.filter(
    (member) => member.kind === 'method' && isForwarder(member),
  );
  return text
    .split('\n')
    .filter(
      (_line, index) =>
        !forwarders.some(({ start, end }) => index + 1 >= start && index + 1 <= end),
    )
    .join('\n');
}
