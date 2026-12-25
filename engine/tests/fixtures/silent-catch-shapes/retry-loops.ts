declare function store(key: string): Promise<void>;
declare const logger: { warn(...parts: unknown[]): void };

export async function triesUntilNoCollision(key: string): Promise<void> {
  let collision = true;
  while (collision) {
    try {
      await store(key);
      collision = false;
    } catch (error) {
      logger.warn('not stored', error);
    }
  }
}

export async function triesUntilDone(key: string): Promise<void> {
  let done = false;
  while (!done) {
    try {
      await store(key);
      done = true;
    } catch (error) {
      logger.warn('not stored', error);
    }
  }
}

export async function triesAtLeastOnce(key: string): Promise<void> {
  let collision = true;
  do {
    try {
      await store(key);
      collision = false;
    } catch (error) {
      logger.warn('not stored', error);
    }
  } while (collision);
}

export async function serves(key: string): Promise<void> {
  let running = true;
  while (running) {
    try {
      await store(key);
      if (key === 'stop') {
        running = false;
      }
    } catch (error) { // swallowed
      logger.warn('not stored', error);
    }
  }
}

export async function givesUp(key: string): Promise<void> {
  let collision = true;
  while (collision) {
    try {
      await store(key);
      collision = false;
    } catch (error) { // swallowed
      logger.warn('not stored', error);
      break;
    }
  }
}

export async function flipsTheWrongWay(key: string): Promise<void> {
  let first = false;
  while (!first) {
    try {
      await store(key);
      first = false;
    } catch (error) { // swallowed
      logger.warn('not stored', error);
    }
  }
}

export async function loopsForever(key: string): Promise<void> {
  let done = false;
  for (;;) {
    try {
      await store(key);
      done = true;
    } catch (error) { // swallowed
      logger.warn('not stored', error);
    }
  }
}

export async function setsTheFlagFromACall(key: string): Promise<void> {
  let done = false;
  while (!done) {
    try {
      await store(key);
      done = isStored(key);
    } catch (error) { // swallowed
      logger.warn('not stored', error);
    }
  }
}

declare function isStored(key: string): boolean;

export async function runsOutOfTries(key: string): Promise<void> {
  let done = false;
  for (let attempt = 0; attempt < 3 && !done; attempt++) {
    try {
      await store(key);
      done = true;
    } catch (error) { // swallowed
      logger.warn('not stored', error);
    }
  }
}

export async function saysThatItRanOutOfTries(key: string): Promise<boolean> {
  let done = false;
  for (let attempt = 0; attempt < 3 && !done; attempt++) {
    try {
      await store(key);
      done = true;
    } catch (error) {
      logger.warn('not stored', error);
    }
  }
  return done;
}
