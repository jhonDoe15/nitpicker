function oneLine(text: string) { return text.replace(/\s+/gu, " ").trim(); }
function splitRoute(text: string) { const [head = "", body = ""] = text.split(" | "); return { head, body }; }
export function f(members: Finding[]) { return members.map((finding) => splitRoute(oneLine(finding.message))); }