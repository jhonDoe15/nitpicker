import { connect } from 'node:net';
import path from 'node:path';
import type { Environment } from '../../../../../shared/processes/environment.mts';
import {
  QUEUED_CALL_LIMIT_MS,
  SERVE,
  TYPED_CALL_LIMIT_MS,
  sharedTypedServer,
} from '../../../../../shared/engine/typed-server/typed-server.mts';
import { findEngine } from '../../../../../shared/engine/engine-binary.mts';
import { runEngineSync } from '../../../../../shared/engine/engine-run.mts';
import { fieldOf, parseJson } from '../../../../../shared/values/readers.mts';
import { valueOr } from '../../../../../shared/values/attempt/attempt.mts';
import {
  nativeCompilerPath,
  type TypeScriptCompiler,
} from '../../typed-engine/compiler-binary.mts';
import {
  type Collected,
  type NativeDiagnostic,
  type ProgramFiles,
  withoutConfigLocation,
  withoutRootConfigLocation,
} from '../native-api.mts';
import type { BesideAnswerer } from './beside-answerer.mts';
import { type AmbientRequest, withAmbientRequest } from './ambient-request.mts';

export const TYPECHECK_COMMAND = 'typescript-typecheck';

export type ServedRequest = {
  readonly configPath: string;
  readonly scopedConfigPath: string | undefined;
  readonly compiler: TypeScriptCompiler;
  readonly environment: Environment;
  readonly reportedRoot?: string | undefined;
  readonly beside?: BesideAnswerer | undefined;
  readonly limitMs?: number;
};

function isNativeDiagnostic(value: unknown): value is NativeDiagnostic {
  return (
    typeof fieldOf(value, 'code') === 'number' &&
    typeof fieldOf(value, 'pos') === 'number' &&
    typeof fieldOf(value, 'end') === 'number' &&
    typeof fieldOf(value, 'text') === 'string'
  );
}

function diagnosticsOf(value: unknown): readonly NativeDiagnostic[] | undefined {
  return Array.isArray(value) && value.every(isNativeDiagnostic) ? value : undefined;
}

function filesOf(value: unknown): ProgramFiles | undefined | false {
  if (value === null || value === undefined) {
    return undefined;
  }
  const complete = fieldOf(value, 'complete');
  const scoped = fieldOf(value, 'scoped');
  return isTextList(complete) && isTextList(scoped) ? { complete, scoped } : false;
}

function isTextList(value: unknown): value is readonly string[] {
  return Array.isArray(value) && value.every((item) => typeof item === 'string');
}

export function collectedFrom(answer: unknown, configPath: string): Collected | undefined {
  if (fieldOf(answer, 'status') !== 0) {
    return undefined;
  }
  const result = fieldOf(answer, 'findings');
  const configErrors = diagnosticsOf(fieldOf(result, 'configErrors'));
  const program = diagnosticsOf(fieldOf(result, 'program'));
  const checked = diagnosticsOf(fieldOf(result, 'diagnostics'));
  const rootFiles = fieldOf(result, 'rootFiles');
  if (configErrors === undefined || program === undefined || checked === undefined) {
    return undefined;
  }
  const files = filesOf(fieldOf(result, 'files'));
  if (typeof rootFiles !== 'number' || files === false) {
    return undefined;
  }
  return {
    hasRootFiles: rootFiles > 0,
    configErrors: configErrors.map((diagnostic) =>
      withoutRootConfigLocation(diagnostic, configPath),
    ),
    diagnostics: [...program.map(withoutConfigLocation), ...checked],
    files,
  };
}

function firstAnswerLine(
  address: string,
  line: string,
  limitMs: number,
): Promise<string | undefined> {
  return new Promise((resolve, reject) => {
    let received = '';
    const socket = connect(address);
    const timer = setTimeout(() => {
      socket.destroy();
    }, limitMs);
    timer.unref();
    socket.setEncoding('utf8');
    socket.on('error', (error) => {
      clearTimeout(timer);
      reject(error);
    });
    socket.on('data', (chunk: string) => {
      received += chunk;
    });
    socket.on('close', () => {
      clearTimeout(timer);
      const end = received.indexOf('\n');
      resolve(end < 0 ? undefined : received.slice(0, end));
    });
    socket.write(`${line}\n`);
  });
}

type Answerer = (line: string) => Promise<string | undefined>;

function answererOf({ environment, limitMs }: ServedRequest): Answerer | undefined {
  const address = sharedTypedServer(environment);
  if (address !== undefined) {
    return async (line) => {
      const limit = limitMs ?? QUEUED_CALL_LIMIT_MS;
      const [exchange] = await Promise.allSettled([firstAnswerLine(address, line, limit)]);
      return exchange.status === 'fulfilled' ? exchange.value : undefined;
    };
  }
  const binary = findEngine(environment);
  return binary === undefined
    ? undefined
    : (line) => {
        const timeoutMs = limitMs ?? TYPED_CALL_LIMIT_MS;
        const { status, stdout } = runEngineSync([SERVE], {
          binary,
          timeoutMs,
          input: `${line}\n`,
        });
        return Promise.resolve(status === 0 ? stdout : undefined);
      };
}

function jobLine(
  compiler: string,
  request: ServedRequest,
  ambient: AmbientRequest | undefined,
): string {
  const { configPath, scopedConfigPath, reportedRoot } = request;
  const scoped = scopedConfigPath === undefined ? [] : ['--scoped', path.resolve(scopedConfigPath)];
  const reported = reportedRoot === undefined ? [] : ['--reported', path.resolve(reportedRoot)];
  const args = [
    '--compiler',
    compiler,
    '--project',
    path.resolve(configPath),
    ...scoped,
    ...reported,
    ...(ambient === undefined ? [] : ['--ambient', JSON.stringify(ambient)]),
  ];
  return JSON.stringify({ command: TYPECHECK_COMMAND, args });
}

/**
 * The type check's diagnostics from the engine, as a compiler of the check's own would collect them: from the run's
 * shared compiler server, or from an engine of the check's own when the run has none. Undefined when neither gives an
 * answer: the check then opens a compiler of its own.
 */
export async function servedCollected(request: ServedRequest): Promise<Collected | undefined> {
  const { environment, beside } = request;
  const compiler = nativeCompilerPath({ compiler: request.compiler, environment });
  const ask = compiler === undefined ? undefined : answererOf(request);
  if (ask === undefined || compiler === undefined) {
    return undefined;
  }
  const answer = await withAmbientRequest(request, async (ambient) => {
    const line = jobLine(compiler, request, ambient);
    return (await beside?.(line)) ?? ask(line);
  });
  return answer === undefined
    ? undefined
    : collectedFrom(
        valueOr(() => parseJson(answer), undefined),
        request.configPath,
      );
}
