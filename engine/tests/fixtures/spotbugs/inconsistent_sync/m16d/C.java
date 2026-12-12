package m16d;
class C {
 int x;
 void w() { x = 1; }
 synchronized int a() { return get(); }
 private int get() { return x; }
}
