export const JOB_START_MARKER = '\u0000nitpicker-job-start\u0000\n';
export const JOB_END_MARKER = '\u0000nitpicker-job-end\u0000\n';

const START = Buffer.from(JOB_START_MARKER);
const END = Buffer.from(JOB_END_MARKER);

export type JobStream = {
  readonly push: (chunk: Buffer, onOutput: (output: Buffer) => void) => boolean;
  readonly flush: (onOutput: (output: Buffer) => void) => void;
};

type StreamState = { pending: Buffer; started: boolean };

function skipToStart(state: StreamState): boolean {
  const start = state.pending.indexOf(START);
  if (start === -1) {
    return false;
  }
  state.started = true;
  state.pending = state.pending.subarray(start + START.length);
  return true;
}

function emitToEnd(state: StreamState, onOutput: (output: Buffer) => void): boolean {
  const end = state.pending.indexOf(END);
  if (end !== -1) {
    onOutput(state.pending.subarray(0, end));
    state.pending = state.pending.subarray(end + END.length);
    state.started = false;
    return true;
  }
  const kept = Math.min(state.pending.length, END.length - 1);
  onOutput(state.pending.subarray(0, state.pending.length - kept));
  state.pending = state.pending.subarray(state.pending.length - kept);
  return false;
}

export function jobStream(): JobStream {
  const state: StreamState = { pending: Buffer.alloc(0), started: false };
  return {
    push(chunk, onOutput) {
      state.pending = Buffer.concat([state.pending, chunk]);
      if (!(state.started || skipToStart(state))) {
        return false;
      }
      return emitToEnd(state, onOutput);
    },
    flush(onOutput) {
      onOutput(state.pending);
      state.pending = Buffer.alloc(0);
    },
  };
}
