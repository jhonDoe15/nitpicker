import axios from "axios";

const slow = axios.create({ baseURL: "/api" });
const fast = axios.create({ baseURL: "/api", timeout: 5000 });
const none = axios.create();
const tmpValue = 1;
const kept = tmpValue;

function log(value: number) {
  console.log("value", value);
  class Inner {
    method() {
      console.warn("not reported: stopped at the class body");
    }
  }
  return value;
  console.error("after return");
}

if (kept === kept || slow !== fast || kept === tmpValue) {
  pair(1);
  pair(1, 2, 3);
}

interface Shape {
  points: number[];
}
const list: string[] = [];

class Service {
  constructor() {}
}
class Other {
  constructor(value: number) {}
}

function typed(a: string) {}
function untyped(a) {}
function numbered(a: number) {}
let items: Array<string> = [];
import { imported } from "./x";
const { picked } = items as any;
same("a", 'a');
same(a.b, a . b);
same(1, 2);
