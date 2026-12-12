package m16c;
class C {
 int x;
 void w() { x = 1; }
 synchronized void a() { get(); }
 private int get() { return x; }
}
