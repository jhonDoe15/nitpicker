declare function run(id: string): number;
declare const logger: { error(...parts: unknown[]): void };
declare const Status: { FAILED: number; NO_ERROR: number };
const FAILED_STATUS = 2;
const NO_ERROR = 0;

export function returnsAFailureConstant(id: string): number {
  try {
    return run(id);
  } catch (error) {
    logger.error(error);
    return FAILED_STATUS;
  }
}

export function returnsAFailureMember(id: string): number {
  try {
    return run(id);
  } catch (error) {
    logger.error(error);
    return Status.FAILED;
  }
}

export function returnsNoError(id: string): number {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return NO_ERROR;
  }
}

export function returnsNoErrorMember(id: string): number {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return Status.NO_ERROR;
  }
}

export function returnsAFallback(id: string, failedFallback: number): number {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return failedFallback;
  }
}
