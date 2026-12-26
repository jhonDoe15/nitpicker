import {
  type ExecuteFixCommand,
  failureText,
} from '../../../../core/fix/tool-steps/commands/fix-command.mts';
import { containedPath } from '../../../../core/fix/tool-steps/paths/contained-path.mts';
import { KOTLIN_FORMATTERS } from '../../adapters/style/jvm-formatters.mts';
import type { PinnedTools } from '../../catalog/java-build.mts';
import type { SpawnResult } from '../../adapters/typed/java-values.mts';
import type { KotlinTools, StyleFile } from '../../adapters/kotlin/typed/kotlin-tool-types.mts';
import {
  type FormatterPlan,
  readWorkspaceFile,
  runFormatterJar,
  withWorkspace,
  writeWorkspaceFile,
} from './formatter-run.mts';

type Invocation = {
  readonly tools: KotlinTools;
  readonly style: StyleFile | undefined;
  readonly directory: string;
  readonly names: readonly string[];
};
type Formatter = {
  readonly operation: string;
  readonly invocation: (request: Invocation) => string[];
  readonly reported: (name: string) => string;
};
type KotlinFormatRequest = {
  readonly formatter: string;
  readonly tools: KotlinTools;
  readonly style: StyleFile | undefined;
  readonly classpath: readonly string[] | undefined;
  readonly executeFixCommand: ExecuteFixCommand;
};
type Sources = ReadonlyMap<string, string | Uint8Array>;
type Formatted = {
  readonly formatted: Map<string, string>;
  readonly unformattable: string[];
};

const ROOT_EDITORCONFIG = { path: '.editorconfig', text: 'root = true\n' };
const DEFAULTS_FILE = 'ktlint-defaults.editorconfig';
const MIRROR = 'workspace';
const PARSE_FAILURE = /^:\d+:\d+: (?:error:|Not a valid Kotlin file)/u;

function ktlintInvocation({ style, directory, names }: Invocation): string[] {
  const defaults = style?.ktlintDefaults;
  if (defaults !== undefined) {
    writeWorkspaceFile(directory, DEFAULTS_FILE, defaults);
  }
  return [
    '--format',
    '--relative',
    ...(defaults === undefined
      ? []
      : [`--editorconfig=${containedPath(directory, DEFAULTS_FILE)}`]),
    '--',
    ...names,
  ];
}

function ktfmtInvocation({ tools, names }: Invocation): string[] {
  const { ktfmtStyle, ktfmtMaxWidth: maxWidth, ktfmtEditorconfig } = tools;
  return [
    `--${ktfmtStyle}-style`,
    ...(maxWidth === undefined ? [] : [`--max-width=${maxWidth}`]),
    ...(ktfmtEditorconfig ? ['--enable-editorconfig'] : []),
    ...names.map((name) => `./${name}`),
  ];
}

const FORMATTERS: ReadonlyMap<string, Formatter> = new Map([
  ['ktlint', { operation: 'ktlint-fix', invocation: ktlintInvocation, reported: (name) => name }],
  [
    'ktfmt',
    { operation: 'ktfmt-fix', invocation: ktfmtInvocation, reported: (name) => `./${name}` },
  ],
]);

export function kotlinFormatterPlan(
  formatter: string,
  pinned: PinnedTools,
): FormatterPlan | undefined {
  const entry = FORMATTERS.get(formatter);
  const tool = KOTLIN_FORMATTERS[formatter];
  if (entry === undefined || tool === undefined) {
    return undefined;
  }
  return {
    label: tool.label,
    operation: entry.operation,
    tools: {
      [formatter]: {
        coordinates: tool.coordinates(pinned),
        transitive: false,
      },
    },
  };
}

function mirrorRoot(directory: string, style: StyleFile | undefined): string {
  const root = containedPath(directory, MIRROR);
  for (const { path: relative, text } of style?.editorconfigs ?? [ROOT_EDITORCONFIG]) {
    writeWorkspaceFile(root, relative, text);
  }
  const offset = style?.offset ?? '';
  return offset === '' ? root : containedPath(root, offset);
}

function parseFailures(
  { stdout, stderr }: SpawnResult,
  names: readonly string[],
  reported: (name: string) => string,
): string[] {
  const lines = `${stdout}\n${stderr}`.split(/\r?\n/u);
  return names.filter((name) =>
    lines.some(
      (line) =>
        line.startsWith(`${reported(name)}:`) &&
        PARSE_FAILURE.test(line.slice(reported(name).length)),
    ),
  );
}

export function kotlinFormat({
  formatter,
  tools,
  style,
  classpath,
  executeFixCommand,
}: KotlinFormatRequest): (sources: Sources) => Formatted {
  const entry = FORMATTERS.get(formatter);
  const tool = KOTLIN_FORMATTERS[formatter];
  if (entry === undefined || tool === undefined) {
    throw new TypeError(`${formatter} is not a Kotlin formatter`);
  }
  const { operation, invocation, reported } = entry;
  const { label, mainClass } = tool;
  return function format(sources) {
    return withWorkspace((directory) => {
      const names = [...sources.keys()];
      const root = mirrorRoot(directory, style);
      for (const [name, content] of sources) {
        writeWorkspaceFile(root, name, content);
      }
      const result = runFormatterJar({
        operation,
        tool: label,
        classpath,
        mainClass,
        args: invocation({ tools, style, directory, names }),
        cwd: root,
        acceptedStatuses: [0, 1],
        executeFixCommand,
      });
      const unformattable = parseFailures(result, names, reported);
      if (formatter === 'ktfmt' && result.status !== 0 && unformattable.length === 0) {
        throw new Error(`${label} failed: ${failureText(result)}`);
      }
      return {
        formatted: new Map(names.map((name) => [name, readWorkspaceFile(root, name)])),
        unformattable,
      };
    });
  };
}
