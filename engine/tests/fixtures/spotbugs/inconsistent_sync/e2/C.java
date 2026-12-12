package e2;
class C {
 int x;
 void w() { x = 1; }
 synchronized void c() { get(); }
 synchronized void d() { get(); }
 private int get() { return x; }
}
