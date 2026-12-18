import { existsSync, readFileSync, realpathSync } from 'node:fs';
import path from 'node:path';
import { parseXml, type XmlElement } from '../../../../../../shared/ingest/report-records.mts';
import { resolveInside as untypedResolveInside } from '../../../../../../shared/conventions/read-inside.mts';
import { missingProjectConfig as untypedMissingProjectConfig } from '../../../../../../shared/conventions/tool-precedence.mts';
import { messageOf } from '../../../../../../shared/values/readers.mts';
import type { Declaration } from '../declared-types.mts';

const resolveInside: (root: string, file: string) => string | undefined = untypedResolveInside;
const missingProjectConfig: (tool: string, looked: string) => string = untypedMissingProjectConfig;

export const SPOTBUGS_LOOKED =
  'SpotBugs settings in the build (excludeFilter, effort or reportLevel of a spotbugs block in a build.gradle(.kts), or excludeFilterFile, effort or threshold of spotbugs-maven-plugin in a pom.xml)';

function linksInside(root: string, file: string): boolean {
  const base = realpathSync(root);
  return realpathSync(file).startsWith(base + path.sep);
}

export function spotbugsFilter(filter: Declaration, root: string): string {
  if (filter.path === undefined) {
    throw new Error(
      `Could not resolve the SpotBugs exclude filter in ${filter.file} (${filter.text ?? ''}): name a file inside the project, such as file("config/spotbugs/exclude.xml") or <excludeFilterFile>config/spotbugs/exclude.xml</excludeFilterFile>`,
    );
  }
  const absolute = resolveInside(root, filter.path);
  if (absolute === undefined || !existsSync(absolute) || !linksInside(root, absolute)) {
    throw new Error(
      missingProjectConfig(
        'spotbugs',
        `${filter.path} (the SpotBugs exclude filter ${filter.file} names)`,
      ),
    );
  }
  let element: XmlElement;
  try {
    element = parseXml(readFileSync(absolute, 'utf8'));
  } catch (error) {
    throw new Error(
      `The SpotBugs exclude filter ${filter.path} is not valid XML: ${messageOf(error)}`,
      { cause: error },
    );
  }
  if (element.name !== 'FindBugsFilter') {
    throw new Error(
      `The SpotBugs exclude filter ${filter.path} has <${element.name}> as its root element; SpotBugs reads <FindBugsFilter>`,
    );
  }
  return absolute;
}
