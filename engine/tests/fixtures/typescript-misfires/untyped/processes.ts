import { spawn } from 'node:child_process';

export function collected(command: string, failures: unknown[]) {
  return new Promise((resolve) => {
    const child = spawn(command);
    child.on('error', (error) => failures.push(error));
    child.on('close', () => resolve(failures));
  });
}

export function unheard(command: string) {
  return new Promise((resolve) => {
    const child = spawn(command);
    child.on('close', resolve);
  });
}

const TYPE_NAMES = ['T', 'U', 'V'];

export function named(holes: number[], taken: Set<string>) {
  const free = TYPE_NAMES.filter((name) => !taken.has(name));
  if (holes.length > free.length) {
    return undefined;
  }
  return holes.map((hole, index) => [hole, free[index]]);
}

export function unproven(holes: number[], taken: Set<string>) {
  const free = TYPE_NAMES.filter((name) => !taken.has(name));
  return holes.map((hole, index) => [hole, free[index]]);
}

export function grown(holes: number[], more: number[], taken: Set<string>) {
  const free = TYPE_NAMES.filter((name) => !taken.has(name));
  if (holes.length > free.length) {
    return undefined;
  }
  holes.push(...more);
  return holes.map((hole, index) => [hole, free[index]]);
}
