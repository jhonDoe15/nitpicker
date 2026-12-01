package p;
class X4 {
  interface I {}
  Object f() { return new I() { String s; { System.out.println(s); } }; }
}
