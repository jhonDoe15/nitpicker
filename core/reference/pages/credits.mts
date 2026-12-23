import { textOf } from '../../../shared/values/readers.mts';
import { REFERENCE_SOURCES } from '../../languages/reference-sources.mts';

const ruffSnapshot: () => { readonly version: unknown } =
  REFERENCE_SOURCES.python.ruff.readSnapshot;
const pinnedToolTextVersion = REFERENCE_SOURCES.java.toolText.pinnedVersion;

function lgplNote(tool: string): string {
  return `${tool} is under the LGPL-2.1, so this page names each rule and its category only; the description is in the documentation each entry links to.`;
}

const ESLINT_CREDIT =
  'The summaries of the ESLint rules are the `meta.docs.description` of each rule, from ESLint, typescript-eslint and the plugins, all under the MIT License.';

export function pageCredits(): Readonly<Record<string, string>> {
  const errorProne = `The summaries are from Error Prone and NullAway ${textOf(pinnedToolTextVersion('errorprone'))}: Error Prone is under the Apache License 2.0 and NullAway under the MIT License.`;
  const spotbugs = lgplNote(`SpotBugs ${textOf(pinnedToolTextVersion('spotbugs'))}`);
  const goLinters =
    'The summaries of the revive, go-critic, modernize and gosec rules are from the documentation of those tools, under the MIT, MIT, BSD-3-Clause and Apache 2.0 licences. The other summaries are written for this reference.';
  return {
    'go-linters': goLinters,
    'go-vet':
      'The summaries are the documentation of the `golang.org/x/tools` analyzers, under the BSD-3-Clause licence.',
    'go-staticcheck': 'The summaries are the check titles of staticcheck, under the MIT License.',
    'java-pmd': `The descriptions of PMD's own rules are from PMD ${textOf(pinnedToolTextVersion('pmd'))}, under its BSD-style licence.`,
    'java-errorprone': errorProne,
    'java-errorprone-m-z': errorProne,
    'java-spotbugs': spotbugs,
    'java-spotbugs-m-z': spotbugs,
    'java-checkstyle': lgplNote(`Checkstyle ${textOf(pinnedToolTextVersion('checkstyle'))}`),
    'kotlin-detekt': `The descriptions of detekt's rules are from detekt ${textOf(pinnedToolTextVersion('detekt'))}, under the Apache License 2.0.`,
    'python-ruff': `The descriptions and examples are from the documentation of ruff ${textOf(ruffSnapshot().version)}, under the MIT License.`,
    'typescript-eslint': ESLINT_CREDIT,
    'typescript-plugins': ESLINT_CREDIT,
  };
}
