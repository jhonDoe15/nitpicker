/**
 * Answers a type check job from an engine call that checks the types beside its own work. Undefined when no such call
 * took the job.
 */
export type BesideAnswerer = (jobLine: string) => Promise<string | undefined>;
