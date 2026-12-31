package threads;
class C06 { void w() { new Thread().start(); }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
