export default class {}
@decorated
class Decorated {
  method() {
    return this;
  }
}
const Named = class Inner {};
abstract class Base {
  field = this.toString();
  static block = (() => this)();
}
export class Exported extends Base {}
declare class Ambient {}
function standalone(this: Window) {
  return this.document;
}
const arrow = () => this;
type Self = typeof globalThis;
interface Fluent {
  next(): this;
}
