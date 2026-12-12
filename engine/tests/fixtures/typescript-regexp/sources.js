const R = RegExp;
new R("a{1,1}");
const { RegExp: D } = globalThis;
D("(?:)?");
(0, RegExp)("[a-a]");
globalThis['RegExp']("a**");
let S; S = RegExp; S("b{0}");
const owned = "c{1,1}"; new RegExp(owned);
const twice = "d{1,1}"; new RegExp(twice); new RegExp(twice);
export const exported = "e{1,1}"; new RegExp(exported);
new RegExp(`f{1,1}`);
new RegExp(`g{1,1}${owned}`);
new RegExp("h{1,1}" +
  "i{1,1}" + 'j\
{1,1}');
new RegExp("a{1,1}\x62{1,1}\u{63}{1,1}");
new RegExp("😀{1,1}x{1,1}");
/😀{1,1}x{1,1}/;
/😀{1,1}x{1,1}/u;
new RegExp(/k{1,1}/.source + "l{1,1}");
new RegExp(/m{1,1}/g);
new RegExp(/n{1,1}/, "i");
new RegExp(...["o{1,1}"]);
new RegExp("p{1,1}", ...["g"]);
const flags = "v"; new RegExp("[a&&a]", flags);
new RegExp("q{1,1}", "uv");
new RegExp(String.raw`\d{1,1}`);
new RegExp(["r{1,1}", "s"].join("|"));
new RegExp(String.fromCharCode(97) + "{1,1}");
new RegExp("t".repeat(2) + "{1,1}");
new RegExp("ab".slice(1) + "{1,1}");
new RegExp("  u ".trim() + "{1,1}");
new RegExp(`${"w"}{1,1}`, `${"g"}`);
function f(RegExp) { return new RegExp("x{1,1}"); }
new window.RegExp("y{1,1}");
new self.RegExp("z{1,1}");
new global.RegExp("A{1,1}");
