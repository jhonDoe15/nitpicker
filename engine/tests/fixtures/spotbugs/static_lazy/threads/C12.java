package threads;
class C12 { Runnable s() { return () -> { synchronized (this) { } }; }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
