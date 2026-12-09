import { readFile } from "node:fs";

export function route(code: number) {
  if (code === 200) return "ok";
  if (code === 201) {
    return "created";
  }
  if (code === 204) return "empty";
  if (code === 301) return "moved";
  if (code === 404) return "missing";
  return readFile;
}

export function small(code: number) {
  if (code) return 1;
  return 2;
}

export const arrow = (code: number) => {
  if (code === 1) return 1;
  if (code === 2) return 2;
  if (code === 3) return 3;
  if (code === 4) return 4;
  if (code === 5) return 5;
  return 0;
};
export const 𝒳 = readFile;
