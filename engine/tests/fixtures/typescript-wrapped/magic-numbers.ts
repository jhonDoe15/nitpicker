const TIMEOUT = 3000;
export const LIMIT = 42 * 7;
let mutable = 15;
var old = 16;
function compute(total: number, rate = 0.25): number {
  const local = 17;
  return total * 1.5 + rate * 18 + local;
}
const nested = () => 19;
const shape = { width: 20, height: -21, depth: +22 };
shape.width = 23;
let assigned;
assigned = 24;
const list = [25, 26];
const item = list[3];
const big = list[4294967294];
const huge = list[4294967295];
const negativeIndex = list[-1];
const bigIndex = list[5n];
const fraction = list[1.5];
parseInt('ff', 16);
Number.parseInt('ff', 36);
Number['parseInt']('ff', 8);
Number[`parseInt`]('ff', 9);
Number?.parseInt('ff', 11);
parseInt('ff', 12, 13);
const total = 27n + 28n;
const ignoredBig = 0n + 1n;
const neg = -29;
const pos = +30;
const negOne = -1;
const plusOne = +1;
const negTwo = -2;
const minusThousand = -1000;
const hexValue = 0x1f + 0o17 + 0b1010 + 1_000_000 + .5 + 5. + 1e3 + 1e400;
enum Colors { Red = 31, Green = -32, Blue = +33 }
type Small = 34;
type Union = 35 | 36 | -37;
type Nested = (38 | 39) | 40;
type Item = Foo[41];
type Pair = Foo[42 | 43];
type Mixed = Foo[44 & 45];
type Deep = Foo[(46 | 47) & 48];
interface Foo { [key: number]: string }
class Holder {
  readonly limit = 49;
  readonly negative = -50;
  plain = 51;
  static readonly count = 52;
  method(): number { return 53; }
}
function respond(res: any, req: any): void {
  res.status(404);
  res.status(700);
  res.sendStatus(500);
  res.json({}, 201);
  res.json(202, {});
  res.redirect(301, '/');
  res.redirect('/', 302);
  error(403);
  fail(404, 405);
  new HttpError(503);
  throw new NotFoundException('x', 404);
  if (res.status === 418) { return; }
  if (419 !== res.statusCode) { return; }
  if (res?.status == 420) { return; }
  res.statusCode = 421;
  res.statusCode += 422;
  if (res.status > 423) { return; }
  ctx.throw(424);
  req.code(425.5);
  (1.23456).toFixed(3);
  value.toPrecision(4);
  value.toFixed(-5);
  something.status(-404);
}
const jsxLike = 54 > 55 ? 56 : 57;
const objectInFunction = () => ({ key: 58 });
export const exported = [59, { inner: 60 }];
const wrapped = (61);
const sum = 62 + 63;
const deep = { list: [64], fn: function () { return 65; } };
for (let i = 66; i < 67; i += 68) {}
let x = 69, y = 70;
const z = [71][0];
setTimeout(() => {}, 72);
const date = new Date(2024, 11, 31);
export default 73;
