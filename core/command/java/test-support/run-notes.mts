export type RunNotes = 'error-prone' | 'none';

const NO_NOTES: RunNotes = 'none';
const ENGINE_OFF = 'the engine is off (NITPICKER_ENGINE=off)';
const STRUCTURE = 'structure';
const NEEDS_BASE = 'repository-hygiene';
const ENGINE_STEPS: readonly (readonly [
  tool: string,
  unchecked: string,
  label?: string | undefined,
  advice?: string,
])[] = [
  ['checkstyle', "nitpicker's Checkstyle checks that run on the engine", 'Checkstyle'],
  ['cpd', 'The copy-paste search', 'PMD CPD'],
  [
    'pmd',
    'The Java rules that only the engine has (ReflectionOnPrivateMemberInTest, UnawaitedAsyncVerificationInTest, ' +
      'GitWithInheritedEnvironmentInTest, LiveScheduledJobInTest, ThreadLocalNeverRemoved, BypassedCollaborator, ' +
      'HttpClientWithoutBootBuilder, SelfBuiltClient, HandBuiltBean, SpringSecurityShadowedMatcher, ' +
      'ConfigurationPropertiesNotValidated, NestedConstraintsNotCascaded, ValidationProviderMissing, ' +
      'ServiceConstraintsNotValidated)',
    undefined,
    'PMD has no such rules; install or fix the engine to check them.',
  ],
  [NEEDS_BASE, 'The search for new members that fall into a silent default', 'another tool'],
  [
    STRUCTURE,
    'The structure metrics (method size, nesting, complexity and the CRAP check)',
    'StructureMetrics',
  ],
  ['design', 'The design rules'],
  [
    STRUCTURE,
    'One condition on a Java type, or one conversion between two types, written again',
    'the check for conditions and conversions written again',
  ],
  [
    STRUCTURE,
    'The rules about reuse in Java and Kotlin (duplicate-definition, exported-name-collision, sibling-copy-edit, ' +
      'near-duplicate, decided-condition, duplicate-branch, integer-slip, result-slip, shorter-condition, ' +
      'shared-used-by-one-feature, public-alternative-bypass)',
  ],
  ['pmd', "nitpicker's Java and Kotlin source rules that run on the engine"],
  ['pmd', "nitpicker's check for annotations that silence PMD, SpotBugs or Error Prone"],
  [STRUCTURE, 'The shallow-module rule', 'another check'],
  [
    STRUCTURE,
    'Regexes, lists and schema types written twice, second libraries, copies of library functions, ' +
      'repeated hook logic, repeated blocks, conflicting defaults and unread settings',
    'the check for restated formats, lists and schemas, libraries, hook logic, repeated blocks, defaults and unread settings',
  ],
  ['duplicates', 'The check for copied code', 'jscpd'],
];
const COMPARED_STEPS = ENGINE_STEPS.toSorted(([left], [right]) => left.localeCompare(right));
const SNAPSHOT_STEPS = ENGINE_STEPS.filter(([tool]) => tool !== NEEDS_BASE);

type Note = { readonly tool: string; readonly message: string };

function errorProneRunNote(files: number): string {
  return `Error Prone compiled all ${String(files)} files of main of the project: no engine.`;
}

function adviceFor(label: string | undefined): string {
  return label === undefined
    ? 'Install or fix the engine to check them.'
    : `nitpicker does not start ${label} in their place; install or fix the engine to check them.`;
}

function engineOffNote(unchecked: string, advice: string): string {
  return `${unchecked} did not run: ${ENGINE_OFF}. ${advice}`;
}

function headNotes(notes: RunNotes, files: number): Note[] {
  return notes === NO_NOTES
    ? []
    : [
        ...ENGINE_STEPS.map(([tool, unchecked, label, advice = adviceFor(label)]) => ({
          tool,
          message: engineOffNote(unchecked, advice),
        })),
        { tool: 'errorprone', message: errorProneRunNote(files) },
      ].toSorted((left, right) => left.tool.localeCompare(right.tool));
}

export function withHeadRunNotes(
  notes: RunNotes,
  files: number,
  others: readonly (Readonly<Record<string, unknown>> & { readonly tool: string })[],
): unknown[] {
  return [
    ...headNotes(notes, files).map(({ tool, message }) => ({
      tool,
      snapshot: 'head',
      rule: 'run-note',
      path: '.',
      message,
    })),
    ...others,
  ].toSorted((left, right) => left.tool.localeCompare(right.tool));
}

export function junitRunNotes(notes: RunNotes): string {
  const lines = headNotes(notes, 1).map(({ tool, message }) =>
    `${tool} (head): ${message}`.replaceAll("'", '&apos;'),
  );
  return lines.length === 0 ? '' : `  <system-out>Notes:\n${lines.join('\n')}</system-out>\n`;
}

export function sarifRunNotes(notes: RunNotes): string {
  const entries = headNotes(notes, 1).map(({ tool, message }) =>
    [
      '            {',
      '              "level": "note",',
      '              "message": {',
      `                "text": ${JSON.stringify(`${tool} (head): ${message}`)}`,
      '              }',
      '            }',
    ].join('\n'),
  );
  return entries.length === 0 ? '[]' : ['[', entries.join(',\n'), '          ]'].join('\n');
}

export function consoleRunNotes(notes: RunNotes, compared = true): string {
  const unchecked = (compared ? COMPARED_STEPS : SNAPSHOT_STEPS).map(
    ([, name]) => `${name.charAt(0).toLowerCase()}${name.slice(1)}`,
  );
  return notes === NO_NOTES ? '' : `Not checked: ${unchecked.join('; ')}, because ${ENGINE_OFF}.\n`;
}
