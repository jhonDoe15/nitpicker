import {
  type ExecuteFixCommand,
  failureText,
} from "../../../../core/fix/tool-steps/commands/fix-command.mts";
import path from "node:path";
import { containedPath } from "../../../../core/fix/tool-steps/paths/contained-path.mts";
import { engineEnvironment } from "../../../../shared/engine/engine-environment.config.mts";
import { JAVA_FORMATTERS, type JavaFormatter } from "../../adapters/style/jvm-formatters.mts";
import { JAVAC_EXPORTS } from "../../maven/maven-lint.mts";
import type { Environment } from "../../../../shared/processes/environment.mts";
import { javaFormatOnEngine, type JavaFormatPlan } from "../../builds/format/format-engine.mts";
import type { PinnedTools } from "../../catalog/java-build.mts";
import {
  type FormatterPlan,
  readWorkspaceFile,
  runFormatterJar,
  withWorkspace,
  writeWorkspaceFile,
} from "./formatter-run.mts";

type JavaFormatRequest = {
  readonly style: string;
  readonly flags?: readonly string[];
  readonly classpath: readonly string[] | undefined;
  readonly java: string;
  readonly version?: string | undefined;
  readonly environment?: Environment | undefined;
  readonly executeFixCommand: ExecuteFixCommand;
};
type Formatted = {
  readonly formatted: Map<string, string>;
  readonly unformattable: string[];
};

type Entry = {
  readonly name: string;
  readonly relative: string;
  readonly content: string | Uint8Array;
};
type Workspace = {
  readonly directory: string;
  readonly entries: readonly Entry[];
  readonly environment: Environment;
};

const OPERATION = "java-format-fix";

export function javaFormatterPlan(
  style: string,
  pinned: PinnedTools,
  version: string | undefined,
): FormatterPlan | undefined {
  const formatter = JAVA_FORMATTERS[style];
  return formatter === undefined
    ? undefined
    : {
        label: formatter.label,
        operation: OPERATION,
        tools: {
          "java-format": {
            coordinates: formatter.coordinates(pinned, version),
            transitive: true,
          },
        },
      };
}

function writtenEntries(
  directory: string,
  sources: ReadonlyMap<string, string | Uint8Array>,
): Entry[] {
  const entries = [...sources].map(([name, content], index) => ({
    name,
    content,
    relative: `${String(index)}/${path.posix.basename(name)}`,
  }));
  for (const { relative, content } of entries) {
    writeWorkspaceFile(directory, relative, content);
  }
  return entries;
}

function readEntries(directory: string, entries: readonly Entry[]): Map<string, string> {
  return new Map(
    entries.map(({ name, relative }) => [name, readWorkspaceFile(directory, relative)]),
  );
}

function leftByEngine(
  formatter: Pick<JavaFormatPlan, "style" | "version" | "flags" | "java">,
  { directory, entries, environment }: Workspace,
): Entry[] {
  const { left } = javaFormatOnEngine(
    {
      ...formatter,
      files: entries.map(({ relative }) => containedPath(directory, relative)),
      task: "replace",
    },
    environment,
    { log: process.stderr },
  );
  const leftFiles = new Set(left);
  return entries.filter((entry) => leftFiles.has(containedPath(directory, entry.relative)));
}

function writtenAgain(directory: string, left: readonly Entry[]): string[] {
  return left.map(({ relative, content }) => writeWorkspaceFile(directory, relative, content));
}

function formatWithJar(
  { classpath, java, flags = [], executeFixCommand }: JavaFormatRequest,
  formatter: JavaFormatter,
  { directory, entries }: Pick<Workspace, "directory" | "entries">,
): string[] {
  const { label, mainClass } = formatter;
  const files = writtenAgain(directory, entries);
  const result = runFormatterJar({
    operation: OPERATION,
    tool: label,
    java,
    classpath,
    mainClass,
    jvmArgs: JAVAC_EXPORTS,
    args: [...formatter.flags, ...flags, "--replace", ...files],
    cwd: directory,
    acceptedStatuses: [0, 1],
    executeFixCommand,
  });
  const unformattable = entries
    .filter((_, at) => result.stderr.includes(`${String(files[at])}:`))
    .map(({ name }) => name);
  if (result.status !== 0 && unformattable.length === 0) {
    throw new Error(`${label} failed: ${failureText(result)}`);
  }
  return unformattable;
}

export function javaFormat(
  request: JavaFormatRequest,
): (sources: ReadonlyMap<string, string | Uint8Array>) => Formatted {
  const { style, version, java, flags = [], environment = engineEnvironment() } = request;
  const formatter = JAVA_FORMATTERS[style];
  if (formatter === undefined) {
    throw new TypeError(`${style} is not a Java formatter`);
  }
  return function format(sources) {
    return withWorkspace((directory) => {
      const entries = writtenEntries(directory, sources);
      const workspace = { directory, entries, environment };
      const left = leftByEngine({ style, version, flags, java }, workspace);
      const unformattable =
        left.length === 0 ? [] : formatWithJar(request, formatter, { directory, entries: left });
      return { formatted: readEntries(directory, entries), unformattable };
    });
  };
}

const LINE_BREAK = /\r\n?/gu;

function sourceText(text: string | Uint8Array): string {
  return typeof text === "string" ? text : Buffer.from(text).toString("utf8");
}

function sameText(formatted: string | undefined, source: string | Uint8Array): boolean {
  return (
    formatted?.replaceAll(LINE_BREAK, "\n") === sourceText(source).replaceAll(LINE_BREAK, "\n")
  );
}

type SourceFormat = (sources: ReadonlyMap<string, string | Uint8Array>) => Formatted;

/**
 * A Java format for a formatter that only the files' vote chose: when it would change more than half of the
 * files, the code does not follow it, so nothing is rewritten and `notes` says why.
 */
export function unlessRefuted(
  format: SourceFormat,
  label: string,
): { readonly format: SourceFormat; readonly notes: () => readonly string[] } {
  const notes: string[] = [];
  function checked(sources: ReadonlyMap<string, string | Uint8Array>): Formatted {
    const result = format(sources);
    const changed = [...sources].filter(
      ([name, text]) =>
        !(result.unformattable.includes(name) || sameText(result.formatted.get(name), text)),
    ).length;
    if (changed * 2 <= sources.size) {
      return result;
    }
    notes.push(
      `${label} was chosen from the files' layout, not from the build, but would change ${String(changed)} of ${String(sources.size)} Java files, so the project does not follow it and Java files were not rewritten: pin "conventions.java.formatter" to format them anyway`,
    );
    return {
      formatted: new Map([...sources].map(([name, text]) => [name, sourceText(text)])),
      unformattable: [],
    };
  }
  return { format: checked, notes: () => [...notes] };
}
