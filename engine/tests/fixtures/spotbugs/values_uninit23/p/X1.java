package p;
class X1 {
  static class B { B(int x){} }
  void f(int y){ new B(y){ int a; { System.out.println(a); } }; }
  static void g(){ new B(1){ int a; { System.out.println(a); } }; }
  void h(){ new Object(){ String s; { System.out.println(s); } }; }
}
