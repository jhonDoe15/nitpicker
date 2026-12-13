export function isValidUrl(value: string): boolean {
  try {
    new URL(value);
    return true;
  } catch {
    return false;
  }
}

export async function isAlive(): Promise<boolean> {
  try {
    await ping();
  } catch {
    return false;
  }
  return status === 200;
}

export function save(): void {
  try {
    write();
  } catch {
    setFailed(true);
  }
  try {
    write();
  } catch {
    this.setState({ failed: true });
  }
  try {
    write();
  } catch {
    toast.error('Could not save');
  }
}

export function read(): unknown {
  try {
    return load();
  } catch {
    return undefined;
  }
}

export function loaded(): boolean {
  try {
    return load().ok;
  } catch {
    return false;
  }
}

export function stop(): void {
  try {
    write();
  } catch {
    setLoading(false);
  }
  try {
    write();
  } catch {
    this.setState({ loading: false });
  }
}

export function idle(setStatus: (value: string) => void) {
  try {
    write();
  } catch {
    setStatus('idle');
  }
}

export function reset(dispatch: (action: object) => void) {
  try {
    write();
  } catch {
    dispatch({ type: 'reset' });
  }
}

export function failed(dispatch: (action: object) => void) {
  try {
    write();
  } catch {
    dispatch({ type: 'save-failed' });
  }
}
