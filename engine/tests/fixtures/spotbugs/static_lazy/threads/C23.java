package threads;
class C23 { static Runnable a() { return new Runnable() { public void run() { } }; }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
