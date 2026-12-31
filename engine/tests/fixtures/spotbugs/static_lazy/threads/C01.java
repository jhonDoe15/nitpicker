package threads;
class C01 { static volatile int v;
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
