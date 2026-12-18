export type ToolCallTask = {
  readonly url: string;
  readonly name: string;
  readonly options: unknown;
};
export type ToolCallBatch = {
  readonly id: number;
  readonly tasks: string;
  readonly limit: number;
  readonly environment: NodeJS.ProcessEnv;
};
export type ToolCallOutcome = {
  readonly error?: { readonly message: string };
  readonly unserved?: true;
};

export const WORKER_DIED = -1;
