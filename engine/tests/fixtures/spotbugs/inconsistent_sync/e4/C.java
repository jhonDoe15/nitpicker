package e4;
class C {
 int x;
 void w() { x = 1; }
 synchronized void c() { set(); }
 synchronized void d() { x = 3; }
 private void set() { x = 2; }
 int r() { return x; }
}
