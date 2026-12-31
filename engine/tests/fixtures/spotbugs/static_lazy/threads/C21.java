package threads;
class C21 implements java.util.concurrent.Callable<String> { public String call() { return null; }
 static Object x; static void m() { if (x == null) x = new Object(); } // li
 static Object y; void n() { y = null; } // st
}
