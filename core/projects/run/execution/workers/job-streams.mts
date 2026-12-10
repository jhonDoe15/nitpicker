export const JOB_END_MARKER = '\u0000nitpicker-job-end\u0000\n';

const MARKER = Buffer.from(JOB_END_MARKER);

export type JobStream = {
  readonly push: (chunk: Buffer, onOutput: (output: Buffer) => void) => boolean;
  readonly flush: (onOutput: (output: Buffer) => void) => void;
};

export function jobStream(): JobStream {
  let pending = Buffer.alloc(0);
  return {
    push(chunk, onOutput) {
      const joined = Buffer.concat([pending, chunk]);
      const end = joined.indexOf(MARKER);
      if (end !== -1) {
        onOutput(joined.subarray(0, end));
        pending = joined.subarray(end + MARKER.length);
        return true;
      }
      const kept = Math.min(joined.length, MARKER.length - 1);
      onOutput(joined.subarray(0, joined.length - kept));
      pending = joined.subarray(joined.length - kept);
      return false;
    },
    flush(onOutput) {
      onOutput(pending);
      pending = Buffer.alloc(0);
    },
  };
}
