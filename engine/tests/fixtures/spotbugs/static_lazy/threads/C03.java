package threads;
class C03 implements Runnable { public void run() {}
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
