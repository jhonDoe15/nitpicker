package loops; import java.io.*;
class My extends Exception { } class My2 { void close() throws Exception { } void closeIt() throws Exception { } void close(int i) throws Exception { } static void close2() throws Exception { } void disconnect() throws Exception { } void shutdown() throws Exception { } void quit() throws Exception { } }
class Sz { int f; static int g; Sz() { try { g(); } catch (Exception e) { } } Sz(int i) { try { w(); } catch (Exception e) { } } static void g() throws Exception { } void w() throws Exception { } void w(int i) throws Exception { } int v() throws Exception { return 1; }
 void b3() { try { g(); } catch (Exception e) { } }
 void b3i() { try { gi(); } catch (IOException e) { } } static void gi() throws IOException { } 
 void b4() { try { w(); } catch (Exception e) { } }
 void b5() { try { w(1); } catch (Exception e) { } }
 void b5p() { try { v(); } catch (Exception e) { } }
 void b6() { try { w(10); } catch (Exception e) { } }
 void b0() { try { } catch (Exception e) { } }
 void b2() { int i = 0; try { i = 1; } catch (Exception e) { } }
 void b3n() { int i = 0; try { i++; } catch (Exception e) { } }
 void b5q() { try { f = 1; } catch (Exception e) { } }
 void b6s() { try { g(); g(); } catch (Exception e) { } }
 private void pr() { try { w(); } catch (Exception e) { } }
 public void pu() { try { w(); } catch (Exception e) { } }
 static void st() { try { g(); } catch (Exception e) { } }
 static void st4(int i) { try { g2(i); } catch (Exception e) { } } static void g2(int i) throws Exception { }
 static { try { g(); } catch (Exception e) { } }
 static void main2(String[] a) { try { g2(1); } catch (Exception e) { } }
 public static void main(String[] a) { try { g2(1); } catch (Exception e) { } }
 protected void finalize() { try { w(); } catch (Exception e) { } }
 void close() { try { w(); } catch (Exception e) { } }
 void ts() { try { Thread.sleep(1000); } catch (Exception e) { } }
 void nx() { try { int i = 0; while (i < 3) i++; } catch (Exception e) { } }
 void ie(Object o) { try { o.wait(); } catch (InterruptedException e) { } } 
 void ie2(Object o) { try { o.wait(); w(1); w(2); } catch (InterruptedException e) { } catch (Exception e) { g = 1; } } 
 void cn(Object o) { try { w(); clone(); clone(); } catch (CloneNotSupportedException e) { } catch (Exception e) { g = 1; } } 
 void rt(Object o) { try { w(); clone(); clone(); } catch (RuntimeException e) { } catch (Exception e) { g = 1; } } 
 void nf(Object o) { try { w(); clone(); clone(); } catch (NumberFormatException e) { } catch (Exception e) { g = 1; } } 
 void th(Object o) { try { w(); clone(); clone(); } catch (Throwable e) { } } 
 void er(Object o) { try { w(); clone(); clone(); } catch (Error e) { } catch (Exception e) { g = 1; } } 
 void en(java.util.Enumeration<?> o) { try { w(); clone(); clone(); } catch (java.util.NoSuchElementException e) { } catch (Exception e) { g = 1; } } 
 void ig(Object o) { try { w(); clone(); clone(); } catch (Exception ignored) { } } 
 void sock(java.net.Socket s) { try { s.close(); s.close(); } catch (IOException e) { } } 
 void z1() { while (g > 0) { try { w(); } catch (Exception e) { continue; } } }
 void z2() { while (g > 0) { try { w(); } catch (Exception e) { break; } } }
 void z3() { try { w(); } catch (Exception e) { return; } }
 void z4() { if (g > 0) { try { w(); } catch (Exception e) { return; } g = 2; } }
 int z5() { while (true) { try { return v(); } catch (Exception e) { } } }
 int z6() { while (true) { try { return v(); } catch (Exception e) { continue; } } }
 int z7() { while (true) { try { w(); w(); return v(); } catch (Exception e) { g = 3; } } }
 void z8() { try { while (true) w(); } catch (Exception e) { } }
 void z9() { try { while (true) { w(); w(); } } catch (Exception e) { } g = 1; }
 void y1() { try { throw new Exception(); } catch (Exception e) { } g = 1; }
 Object y2() { Object o = null; try { w(1); w(2); o = this; } catch (Exception e) { } return o; }
 Object y3() { try { w(1); w(2); } catch (Exception e) { } return this; }
 Object y4() { try { w(1); w(2); } catch (Exception e) { } return String.valueOf(1); }
 boolean y5() { try { w(1); w(2); } catch (Exception e) { } return g > 1; }
 int y6() { try { w(1); w(2); } catch (Exception e) { } return f; }
 int y7() { try { w(1); w(2); } catch (Exception e) { } return 100; }
 int y8() { try { w(1); w(2); } catch (Exception e) { } return -1; }
 long y9() { try { w(1); w(2); } catch (Exception e) { } return 5L; }
 long x1(long q) { try { w(1); w(2); } catch (Exception e) { } return q; }
 int x2() { try { w(1); w(2); } catch (Exception e) { } return g; }
 int x3(int q) { try { w(1); w(2); } catch (Exception e) { } return q + 1; }
 boolean x4() { try { w(1); w(2); } catch (Exception e) { } return true; }
 Object x5() { try { w(1); w(2); } catch (Exception e) { } return "a"; }
 Object x6() { try { w(1); w(2); } catch (Exception e) { } return null; }
 void x7(Object q) { try { w(1); w(2); } catch (Exception e) { } synchronized (q) { g = 1; } }
 void x8(Object q) { try { w(1); w(2); } catch (Exception e) { } throw new RuntimeException(); }
 void x9(RuntimeException q) { try { w(1); w(2); } catch (Exception e) { } throw q; }
}
