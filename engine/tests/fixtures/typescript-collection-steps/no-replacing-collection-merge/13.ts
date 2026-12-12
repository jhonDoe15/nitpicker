export function f(parts: Record<string, string[]>[], ctx: { all: Record<string, string[]> }) {
  for (const part of parts) Object.assign(ctx.all, part); }