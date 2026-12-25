const STATUS_LINE = /^\{"status":(\d+)(?:,"megabytes":(\d+))?(,"retire":true)?\}$/u;

export type HostStatus = {
  readonly status: number | undefined;
  readonly megabytes: number | undefined;
  readonly retire: boolean;
};

function numberOf(digits: string | undefined): number | undefined {
  return digits === undefined ? undefined : Number(digits);
}

export function statusOf(line: string): HostStatus {
  const match = STATUS_LINE.exec(line);
  return {
    status: numberOf(match?.[1]),
    megabytes: numberOf(match?.[2]),
    retire: match?.[3] !== undefined,
  };
}
