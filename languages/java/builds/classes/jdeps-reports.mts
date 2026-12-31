import type { SpawnResult } from '../../adapters/typed/java-values.mts';
import {
  closeSync,
  cpSync,
  mkdtempSync,
  existsSync,
  fstatSync,
  openSync,
  readdirSync,
  readSync,
  writeFileSync,
  writeSync,
} from 'node:fs';
import path from 'node:path';
import { StringDecoder } from 'node:string_decoder';
import { runTemporaryFolder } from '../../../../shared/processes/run-folder/run-folder.mts';
import { classEdgesOnEngine } from './class-edges-engine.mts';
import type { EngineEnvironment } from '../../../../shared/engine/engine-run.mts';
import { removeQuietly } from '../../../../shared/values/cleanup/remove-quietly.mts';
import { hostedToolSpawn, type ToolOptions } from '../host/client/host-tools.mts';
import { fieldOf, textOf } from '../../../../shared/values/readers.mts';
import { insideFolder } from '../../../../shared/paths/contained-path.mts';

const MODULE_INFO = 'module-info.class';

type Classes = {
  readonly mainClasses: ReadonlySet<string>;
  readonly testClasses: ReadonlySet<string>;
};
type Edges = { readonly main: string; readonly test: string };
type ToolSpawn = (command: string, args: readonly string[], options: ToolOptions) => SpawnResult;
type JdepsRun = {
  readonly command: string;
  readonly cwd: string | undefined;
  readonly directories: readonly string[];
  readonly spawn: ToolSpawn;
};
type JdepsCommand = JdepsRun & { readonly outputFile: string };
type JdepsWrite = JdepsRun & {
  readonly reportDir: string;
  readonly environment: EngineEnvironment;
};
type Targets = { readonly main: number; readonly test: number };
type JdepsReports = {
  readonly command: string;
  readonly cwd: string | undefined;
  readonly mainDirectories: readonly string[];
  readonly testDirectories: readonly string[];
  readonly isLeftOut?: (className: string) => boolean;
  readonly reportDir: string;
  readonly spawn?: ToolSpawn | undefined;
  readonly environment?: EngineEnvironment;
};

const CHUNK_BYTES = 1024 * 1024;
const JDEPS_OUTPUT = 'jdeps-output.txt';
const EDGE = /^\s+(\S+)\s+->\s+\S+/u;
const SKIPPED_CLASSES = new Set([MODULE_INFO, 'package-info.class']);

export function classNamesIn(directory: unknown): string[] {
  return typeof directory === 'string' && existsSync(directory)
    ? readdirSync(directory, { recursive: true, withFileTypes: true })
        .filter((entry) => entry.isFile() && entry.name.endsWith('.class'))
        .filter((entry) => !SKIPPED_CLASSES.has(entry.name))
        .map((entry) =>
          path
            .relative(directory, path.join(entry.parentPath, entry.name))
            .replaceAll('\\', '/')
            .replace(/\.class$/u, '')
            .replaceAll('/', '.'),
        )
        .sort()
    : [];
}

function sourceOf(line: string): string {
  return textOf(EDGE.exec(line)?.[1]);
}

function linesOf(selected: readonly string[]): string {
  return selected.map((line) => `${line}\n`).join('');
}

export function splitJdepsEdges(text: string, { mainClasses, testClasses }: Classes): Edges {
  const edges = text.split(/\r?\n/u).filter((line) => EDGE.test(line));
  return {
    main: linesOf(edges.filter((line) => mainClasses.has(sourceOf(line)))),
    test: linesOf(
      edges.filter((line) => !mainClasses.has(sourceOf(line)) && testClasses.has(sourceOf(line))),
    ),
  };
}

function runJdepsCommand({ command, cwd, directories, outputFile, spawn }: JdepsCommand): void {
  const output = openSync(outputFile, 'w');
  try {
    const result = spawn(command, ['-verbose:class', '-filter:none', ...directories], {
      cwd,
      encoding: 'utf8',
      stdio: ['ignore', output, 'pipe'],
      stdoutFile: outputFile,
    });
    const error = fieldOf(result, 'error');
    const status = fieldOf(result, 'status');
    if (error !== undefined || status !== 0) {
      const reason = error === undefined ? fieldOf(result, 'stderr') : fieldOf(error, 'message');
      throw new Error(`jdeps failed with exit code ${String(status)}: ${textOf(reason)}`);
    }
  } finally {
    closeSync(output);
  }
}

function runJdeps(context: JdepsCommand): void {
  if (!context.directories.some((directory) => existsSync(path.join(directory, MODULE_INFO)))) {
    runJdepsCommand(context);
    return;
  }
  const staged = mkdtempSync(path.join(runTemporaryFolder(), 'nitpicker-jdeps-'));
  try {
    const directories = context.directories.map((directory, index) => {
      const target = insideFolder(staged, String(index), 'Staged classes');
      cpSync(directory, target, {
        recursive: true,
        filter: (file) => path.basename(file) !== MODULE_INFO,
      });
      return target;
    });
    runJdepsCommand({ ...context, directories });
  } finally {
    removeQuietly(staged);
  }
}

function chunkStarts(descriptor: number): number[] {
  const size = fstatSync(descriptor).size;
  return Array.from({ length: Math.ceil(size / CHUNK_BYTES) }, (_, index) => index * CHUNK_BYTES);
}

function splitFile(file: string, classes: Classes, targets: Targets): void {
  const input = openSync(file, 'r');
  const decoder = new StringDecoder('utf8');
  const buffer = Buffer.alloc(CHUNK_BYTES);
  let rest = '';
  function write(text: string): void {
    const edges = splitJdepsEdges(text, classes);
    writeSync(targets.main, edges.main);
    writeSync(targets.test, edges.test);
  }
  try {
    for (const position of chunkStarts(input)) {
      const lines = (
        rest + decoder.write(buffer.subarray(0, readSync(input, buffer, 0, CHUNK_BYTES, position)))
      ).split('\n');
      rest = textOf(lines.pop());
      write(lines.join('\n'));
    }
    write(rest + decoder.end());
  } finally {
    closeSync(input);
  }
}

function writeEdges(
  { command, cwd, directories, reportDir, spawn, environment }: JdepsWrite,
  classes: Classes,
): void {
  const targets = {
    main: openSync(path.join(reportDir, 'jdeps.txt'), 'w'),
    test: openSync(path.join(reportDir, 'jdeps-test.txt'), 'w'),
  };
  const outputFile = path.join(reportDir, JDEPS_OUTPUT);
  try {
    if (directories.length > 0) {
      if (
        !classEdgesOnEngine({ directories, out: outputFile }, environment, { log: process.stderr })
      ) {
        runJdeps({ command, cwd, directories, outputFile, spawn });
      }
      splitFile(outputFile, classes, targets);
    }
  } finally {
    closeSync(targets.main);
    closeSync(targets.test);
    removeQuietly(outputFile);
  }
}

export function writeJdepsReports({
  command,
  cwd,
  mainDirectories,
  testDirectories,
  isLeftOut = () => false,
  reportDir,
  spawn = hostedToolSpawn,
  environment = process.env,
}: JdepsReports): void {
  const mainClasses = mainDirectories.flatMap(classNamesIn).filter((name) => !isLeftOut(name));
  const testClasses = testDirectories.flatMap(classNamesIn);
  const directories = [...mainDirectories, ...testDirectories].filter(
    (directory) => classNamesIn(directory).length > 0,
  );
  writeEdges(
    { command, cwd, directories, reportDir, spawn, environment },
    { mainClasses: new Set(mainClasses), testClasses: new Set(testClasses) },
  );
  writeFileSync(
    path.join(reportDir, 'jdeps-classes.txt'),
    mainClasses.map((name) => `${name}\n`).join(''),
  );
}
