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

declare const EXIT_FAILURE: number;
declare const DEFAULT_LIMIT: number;
declare const EMPTY: string;
declare const ExitCode: { Failure: number };
declare const options: { failure: number };

export function returnsAnExitFailure(id: string): unknown {
  try {
    return run(id);
  } catch (error) {
    logger.error(error);
    return EXIT_FAILURE;
  }
}

export function returnsAnEnumFailure(id: string): unknown {
  try {
    return run(id);
  } catch (error) {
    logger.error(error);
    return ExitCode.Failure;
  }
}

export function returnsTheWord(id: string): unknown {
  try {
    return run(id);
  } catch (error) {
    logger.error(error);
    return 'failed';
  }
}

export function returnsNothingWrong(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return 'no error';
  }
}

export function returnsAPlainCode(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return 1;
  }
}

export function returnsMinusOne(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return -1;
  }
}

export function returnsADefault(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return DEFAULT_LIMIT;
  }
}

export function returnsEmpty(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return EMPTY;
  }
}

export function returnsAFieldOfAValue(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return options.failure;
  }
}

export function returnsADefaultNamedAfterErrors(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return DEFAULT_ERROR_LIMIT;
  }
}

export function returnsAnUpperBound(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return Settings.MAX_FAILED;
  }
}

export function returnsAFallback(id: string): unknown {
  try {
    return run(id);
  } catch (error) { // swallowed
    logger.error(error);
    return BYTES_FAILURE_FALLBACK;
  }
}
