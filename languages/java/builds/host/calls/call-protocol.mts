export const CALL_DONE = '\u0000nitpicker-call:';

export function doneMarker(id: string): string {
  return `${CALL_DONE}${id}:`;
}
