import type { ProcessResult, RustContext } from '../rust-types.mts';

type Span = {
  readonly file: string;
  readonly line: number;
  readonly column?: number;
  readonly expansion?: Span;
};

type Message = {
  readonly level: string;
  readonly code?: string | undefined;
  readonly text: string;
  readonly spans: readonly Span[];
  readonly kind?: string;
  readonly srcPath?: string;
  readonly name?: string;
  readonly notes?: readonly string[];
  readonly manifestPath?: string;
};

function spanJson(span: Span): object {
  const chain = [span];
  for (const current of chain) {
    if (current.expansion !== undefined) {
      chain.push(current.expansion);
    }
  }
  return (
    chain.toReversed().reduce<object | undefined>(
      (inner, { file, line, column = 1 }) => ({
        file_name: file,
        line_start: line,
        column_start: column,
        is_primary: true,
        ...(inner === undefined ? {} : { expansion: { span: inner } }),
      }),
      undefined,
    ) ?? {}
  );
}

/** One line of `cargo ... --message-format=json` output for a compiler message. */
export function compilerMessage({
  level,
  code,
  text,
  spans,
  kind = 'lib',
  srcPath = '/work/src/lib.rs',
  name,
  notes = [],
  manifestPath,
}: Message): string {
  return JSON.stringify({
    reason: 'compiler-message',
    manifest_path: manifestPath,
    target: { kind: [kind], src_path: srcPath, name },
    message: {
      level,
      code: code === undefined ? null : { code },
      message: text,
      spans: spans.map(spanJson),
      children: notes.map((note) => ({ level: 'note', message: note })),
    },
  });
}

export function metadataJson(workspaceRoot: string, edition = '2021', folder = '.'): string {
  return JSON.stringify({
    workspace_root: workspaceRoot,
    workspace_members: ['demo 0.1.0'],
    packages: [
      {
        id: 'demo 0.1.0',
        name: 'demo',
        manifest_path: `${workspaceRoot}/${folder === '.' ? '' : `${folder}/`}Cargo.toml`,
        edition,
        targets: [{ kind: ['lib'], src_path: `${workspaceRoot}/src/lib.rs` }],
      },
    ],
  });
}

/** A context whose cargo always answers with `result`, recording the arguments of each call. */
export function replyingContext(
  projectRoot: string,
  result: ProcessResult,
): { context: RustContext; calls: (readonly string[])[] } {
  const calls: (readonly string[])[] = [];
  const context: RustContext = {
    projectRoot,
    liveRoot: projectRoot,
    environment: {},
    spawn: (_program, args) => {
      calls.push(args);
      return result;
    },
    timeoutMs: 1000,
    targetDirectory: '/cache/head',
    snapshot: 'head',
  };
  return { context, calls };
}
