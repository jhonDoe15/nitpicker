package e3;
class C {
 int x;
 void w() { x = 1; }
 synchronized void c() { set(); }
 private void set() { x = 2; }
 int r() { return x; }
}
