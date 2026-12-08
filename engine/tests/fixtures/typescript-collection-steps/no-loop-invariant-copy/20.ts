export function f(xs: Row[], seen: Set<string>, out: Map<string, Set<string>>) { for (const x of xs) {
  out.set(x.id, new Set(seen)); } }