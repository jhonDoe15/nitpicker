/** Sets `name` in this process's environment, so the processes it starts inherit it; the result puts it back. */
export function exportVariable(name: string, value: string): () => void {
  const previous = process.env[name];
  process.env[name] = value;
  return () => {
    if (previous === undefined) {
      Reflect.deleteProperty(process.env, name);
    } else {
      process.env[name] = previous;
    }
  };
}
