package threads;
class C05 { Thread t = new Thread();
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
