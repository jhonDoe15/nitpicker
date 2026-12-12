type Props = { id?: string }; export const p: Props = { id: "" }; export function f(m: Props, out: string[]) { if (m.id) { out.push(m.id); } }
