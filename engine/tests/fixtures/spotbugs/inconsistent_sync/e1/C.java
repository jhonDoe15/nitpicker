package e1;
class C {
 int x;
 void w() { x = 1; }
 synchronized int a() { return x; }
 synchronized void c() { get(); }
 private int get() { return x; }
}
