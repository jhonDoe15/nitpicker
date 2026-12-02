package p;
class X2 {
  void f(int y){ int cap = y; new Object(){ int a = cap; { System.out.println(a); } int b; { System.out.println(b); } }; }
}
