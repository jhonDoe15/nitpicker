export async function load(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed');
  }
}

export async function withOptions(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed', { retry: true });
  }
}

export async function emptyOptions(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed', {});
  }
}

export async function emptyOptionsWithComment(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed', { /* none */ });
  }
}

export async function spreadOptions(read: () => Promise<string>, extra: object) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed', { ...extra });
  }
}

export async function wrongCause(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    throw new Error('load failed', { cause: 'other' });
  }
}

export async function destructured(read: () => Promise<string>) {
  try {
    return await read();
  } catch ({ message }) {
    throw new Error(String(message));
  }
}

export async function shadowed(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    const fail = (error: unknown) => new Error('inner');
    throw fail(error);
  }
}

export async function shadowedInBlock(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    {
      const error = 1;
      throw new Error(`load failed ${error}`);
    }
  }
}

export async function noMessage(read: () => Promise<string>) {
  try {
    return await read();
  } catch (failure) {
    throw new Error();
  }
}

export async function spreadArguments(read: () => Promise<string>, parts: [string]) {
  try {
    return await read();
  } catch (error) {
    throw new Error(...parts);
  }
}

export async function rejected(read: () => Promise<string>) {
  try {
    return await read();
  } catch (error) {
    return Promise.reject(new Error('rejected', { code: 1, }));
  }
}

export async function bindingLess(read: () => Promise<string>) {
  try {
    return await read();
  } catch {
    throw new Error('load failed');
  }
}
