import type { GraphRun } from './graph-build.mts';
import type { GraphEntryRequest } from '../cruiser/cruiser-process.mts';

type Stream = Pick<NodeJS.WriteStream, 'write'>;
type Streams = { readonly stdout: Stream; readonly stderr: Stream };

const WRITE_METHOD = 'write';

function methodOf(stream: Stream): unknown {
  return Reflect.get(stream, WRITE_METHOD);
}

function collectedFrom(stream: Stream): { readonly text: () => string; readonly end: () => void } {
  const written: string[] = [];
  const original = methodOf(stream);
  Reflect.set(stream, WRITE_METHOD, (chunk: unknown) => {
    written.push(chunk instanceof Uint8Array ? Buffer.from(chunk).toString('utf8') : String(chunk));
    return true;
  });
  return {
    text: () => written.join(''),
    end: () => Reflect.set(stream, WRITE_METHOD, original),
  };
}

/**
 * Builds a graph in this process, with the result a graph child gives. A host that runs several analyzers keeps the
 * modules it loads for them and saves the child's start.
 */
export async function graphRunInProcess(
  request: GraphEntryRequest,
  streams: Streams = process,
): Promise<GraphRun> {
  const { graphRunHere } = await import('../graph-entry/graph-entry.mts');
  const folder = process.cwd();
  const stdout = collectedFrom(streams.stdout);
  const stderr = collectedFrom(streams.stderr);
  process.chdir(request.projectRoot);
  try {
    const status = await graphRunHere(request, streams);
    return { status, signal: undefined, stdout: stdout.text(), stderr: stderr.text() };
  } finally {
    process.chdir(folder);
    stdout.end();
    stderr.end();
  }
}
