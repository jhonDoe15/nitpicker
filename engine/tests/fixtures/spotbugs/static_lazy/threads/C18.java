package threads;
class C18 { Runnable q() { return () -> { if (x == null) x = new Object(); }; }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
