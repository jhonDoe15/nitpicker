package loops;
import java.io.*; import java.util.*; import java.sql.*;

class Dy { void nop() { } int f; boolean g; Object o; void work() throws Exception { } void io() throws IOException { } void cl() throws CloneNotSupportedException { } void fnf() throws FileNotFoundException { } void nsf() throws NoSuchFieldException { } void my() throws My { } void sql() throws SQLException { }
 void m0() throws Exception { try { work(); work(); } catch (Exception e) { } }
 void m1() throws Exception { try { io(); } catch (Exception e) { } }
 void m2() throws Exception { try { f=1/f; f=2/f; } catch (RuntimeException e) { } }
 void m3() throws Exception { try { f=1/f; f=2/f; } catch (Error e) { } }
 void m4() throws Exception { try { work(); work(); } catch (Throwable e) { } }
 void m5() throws Exception { try { Thread.sleep(1); } catch (InterruptedException e) { } }
 void m6() throws Exception { try { cl(); } catch (CloneNotSupportedException e) { } }
 void m7() throws Exception { try { Class.forName("a"); } catch (ClassNotFoundException e) { } }
 void m8() throws Exception { try { f=Integer.parseInt("a"); } catch (NumberFormatException e) { } }
 void m9() throws Exception { try { f=1/f; f=2/f; } catch (IllegalStateException e) { } }
 void m10() throws Exception { try { f=1/f; f=2/f; } catch (NullPointerException e) { } }
 void m11() throws Exception { try { f=1/f; f=2/f; } catch (ArithmeticException e) { } }
 void m12() throws Exception { try { f=1/f; f=2/f; } catch (ClassCastException e) { } }
 void m13() throws Exception { try { f=1/f; f=2/f; } catch (IllegalArgumentException e) { } }
 void m14() throws Exception { try { fnf(); } catch (FileNotFoundException e) { } }
 void m15() throws Exception { try { nsf(); } catch (NoSuchFieldException e) { } }
 void m16() throws Exception { try { f=1/f; f=2/f; } catch (OutOfMemoryError e) { } }
 void m17() throws Exception { try { f=1/f; f=2/f; } catch (StackOverflowError e) { } }
 void m18() throws Exception { try { my(); } catch (My e) { } }
 void m19() throws Exception { try { sql(); } catch (SQLException e) { } }
 void m20() throws Exception { try { f=1/f; f=2/f; } catch (SecurityException e) { } }
 void m21() throws Exception { try { f=1/f; f=2/f; } catch (IndexOutOfBoundsException e) { } }
 void m22() throws Exception { try { Class.forName("a").newInstance(); } catch (ReflectiveOperationException e) { } }
 void m23() throws Exception { try { io(); } catch (RuntimeException | IOException e) { } }
 void m24() throws Exception { try { io(); Class.forName("a"); } catch (ClassNotFoundException | IOException e) { } }
 void m25() throws Exception { try { work(); work(); } catch (Exception e) { ; } }
 void m26() throws Exception { try { work(); work(); } catch (Exception e) { Exception q = e; } }
 void m27() throws Exception { try { work(); work(); } catch (Exception e) { int q = 1; } }
 void m28() throws Exception { try { work(); work(); } catch (Exception e) { return; } nop(); }
 void m29() throws Exception { try { work(); work(); } catch (Exception e) { throw e; } }
 void m30() throws Exception { try { work(); work(); } catch (Exception e) { o = null; } }
 void m31() throws Exception { while (g) { try { work(); work(); } catch (Exception e) { } } }
 void m32() throws Exception { while (g) { try { work(); work(); } catch (Exception e) { continue; } nop(); } }
 void m33() throws Exception { while (g) { try { work(); work(); } catch (Exception e) { break; } nop(); } }
 void m34() throws Exception { for (int i = 0; i < 3; i++) { try { work(); work(); } catch (Exception e) { } } }
 void m35() throws Exception { if (g) { try { work(); work(); } catch (Exception e) { } } else nop(); }
 void m36() throws Exception { if (g) { try { work(); work(); } catch (Exception e) { } } nop(); }
 void m37() throws Exception { try { work(); work(); } catch (Exception e) { } finally { nop(); } }
 void m38() throws Exception { try { work(); work(); } finally { nop(); } }
 void m39() throws Exception { try { work(); work(); } catch (IllegalStateException e) { } catch (Exception e) { } }
 void m40() throws Exception { try { work(); work(); } catch (IllegalStateException e) { nop(); } catch (Exception e) { } }
 void m41() throws Exception { try { work(); work(); } catch (IllegalStateException e) { } catch (Exception e) { nop(); } }
 void m42() throws Exception { synchronized (this) { try { work(); work(); } catch (Exception e) { } } }
 void m43() throws Exception { synchronized (this) { try { work(); work(); } catch (Exception e) { } } nop(); }
 void m44() throws Exception { try { try { work(); work(); } catch (Exception e) { } } catch (RuntimeException e) { nop(); } }
 void m45() throws Exception { try (InputStream i = new FileInputStream("a")) { work(); } catch (Exception e) { } }
 void m46() throws Exception { try (InputStream i = new FileInputStream("a")) { work(); } catch (Exception e) { } }
 void m47() throws Exception { new FileInputStream("a").close(); try { work(); work(); } catch (Exception e) { } }
 void m48() throws Exception { InputStream i = new FileInputStream("a"); try { i.close(); } catch (Exception e) { } }
 void m49() throws Exception { InputStream i = new FileInputStream("a"); try { i.close(); } catch (Exception e) { } }
 void m50() throws Exception { try { new FileInputStream("a").close(); } catch (Exception e) { } }
 void m51() throws Exception { try { new FileInputStream("a").close(); } catch (Exception e) { } }
 void m52() throws Exception { InputStream i = null; try { i.close(); } catch (Exception e) { } }
 void m53() throws Exception { Closeable i = null; try { i.close(); } catch (Exception e) { } }
 void m54() throws Exception { My2 i = null; try { i.close(); } catch (Exception e) { } }
 void m55() throws Exception { My2 i = null; try { i.close(); work(); } catch (Exception e) { } }
 void m56() throws Exception { My2 i = null; try { work(); i.close(); } catch (Exception e) { } }
 void m57() throws Exception { Connection i = null; try { i.close(); } catch (Exception e) { } }
 void m58() throws Exception { ResultSet i = null; try { i.close(); } catch (SQLException e) { } }
 void m59() throws Exception { My2 i = null; try { i.closeIt(); } catch (Exception e) { } }
 void m60() throws Exception { My2 i = null; try { if (i != null) i.close(); } catch (Exception e) { } }
 void m61() throws Exception { My2 i = null; try { i.close(1); } catch (Exception e) { } }
 void m62() throws Exception { My2 i = null; try { i.disconnect(); } catch (Exception e) { } }
 void m63() throws Exception { My2 i = null; try { i.shutdown(); } catch (Exception e) { } }
 void m64() throws Exception { My2 i = null; try { i.quit(); } catch (Exception e) { } }
 void m65() throws Exception { My2 i = null; try { My2.close2(); } catch (Exception e) { } }
 void m66() throws Exception { try { Thread.sleep(1); } catch (Exception e) { } }
 void m67() throws Exception { try { o.wait(); } catch (InterruptedException e) { } }
 void m68() throws Exception { try { Thread.currentThread().join(); } catch (Exception e) { } }
 void m69() throws Exception { try { f = Integer.parseInt("a"); } catch (Exception e) { } }
 void m70() throws Exception { try { Class.forName("a"); } catch (Exception e) { } }
 void m71() throws Exception { try { Class.forName("a"); } catch (Throwable e) { } }
 void m72() throws Exception { try { f = 1; } catch (Exception e) { } }
 void m73() throws Exception { try { nop(); return; } catch (Exception e) { } }
 void m74() throws Exception { try { work(); return; } catch (Exception e) { } nop(); }
 void m75() throws Exception { try { work(); if (g) return; } catch (Exception e) { } }
 void m76() throws Exception { try { throw new Exception(); } catch (Exception e) { } }
 void m77() throws Exception { try { System.exit(1); } catch (Exception e) { } }
 void m78() throws Exception { try { System.out.println(); } catch (Exception e) { } }
 void m79() throws Exception { try { My2.class.getMethod("a").setAccessible(true); } catch (Exception e) { } }
 void m80() throws Exception { Runnable r = () -> { try { work(); work(); } catch (Exception e) { } }; }
 void m81() throws Exception { Runnable r = () -> { try { work(); work(); } catch (Exception e) { } nop(); }; }
 void m82() throws Exception { new Object() { void q() { try { work(); work(); } catch (Exception e) { } } }; }
 void m83() throws Exception { switch (f) { case 1: try { work(); work(); } catch (Exception e) { } break; case 2: nop(); } }
 void m84() throws Exception { switch (f) { case 1: try { work(); work(); } catch (Exception e) { } case 2: nop(); } }
 void m85() throws Exception { do { try { work(); work(); } catch (Exception e) { } } while (g); }
 void m86() throws Exception { while (true) { try { work(); work(); } catch (Exception e) { } } }
 void m87() throws Exception { a: { try { work(); work(); } catch (Exception e) { break a; } nop(); } }
 void m88() throws Exception { try { work(); work(); } catch (Exception e) { { } } }
 void m89() throws Exception { try { work(); work(); } catch (Exception e) { if (g) { } } }
 void m90() throws Exception { try { work(); work(); } catch (Exception e) { if (false) nop(); } }
 void m91() throws Exception { try { work(); work(); } catch (Exception e) { } catch (Throwable t) { } }
 void m92() throws Exception { try { work(); work(); } catch (Exception e) { } try { work(); work(); } catch (Exception e) { } }
 int m93() throws Exception { try { work(); work(); } catch (Exception e) { } return 1; }
 int m94() throws Exception { try { work(); work(); } catch (Exception e) { return 1; } return 2; }
 int m95() throws Exception { try { work(); work(); } catch (Exception e) { return 1; } return 1; }
 int m96() throws Exception { int r = 1; try { work(); work(); } catch (Exception e) { } return r; }
 int m97() throws Exception { int r = 1; try { work(); work(); } catch (Exception e) { return r; } nop(); return r; }
 int m98() throws Exception { try { return 1; } catch (Exception e) { } return 2; }
 int m99() throws Exception { try { work(); return 1; } catch (Exception e) { return 1; } }
 int m100() throws Exception { try { work(); work(); } catch (Exception e) { return 0; } return 0; }
 int m101() throws Exception { try { work(); work(); } catch (Exception e) { return f; } return 0; }
 Object m102() throws Exception { try { return o; } catch (Exception e) { return null; } }
 Object m103() throws Exception { try { work(); return o; } catch (Exception e) { return null; } }
 Object m104() throws Exception { try { work(); return o; } catch (Exception e) { return this; } }
 Object m105() throws Exception { try { work(); return o; } catch (Exception e) { return ""; } }
 void m106() throws Exception {  try {
 work(); work();
 } catch (Exception e) { return; }
 nop(); }
 void m107() throws Exception {  try {
 work(); work();
 } catch (Exception e) {
 return; }
 nop(); }
 void m108() throws Exception {  try {
 work(); work();
 } catch (Exception e) { }
 nop(); }
 void m109() throws Exception {  try {
 work(); work();
 } catch (Exception e) { } finally { nop(); } }
 void m110() throws Exception {  while (g) {
 try {
 work(); work();
 } catch (Exception e) { }
 } }
 void m111() throws Exception { while (g) {
 try {
 work(); work();
 } catch (Exception e) { continue; }
 nop();
 } }
 void m112() throws Exception { if (g) {
 try {
 work(); work();
 } catch (Exception e) { }
 }
 nop(); }
 void m113() throws Exception { if (g) {
 try {
 work(); work();
 } catch (Exception e) { }
 } else {
 nop(); } }
 void m114() throws Exception { if (g)
 try {
 work(); work();
 } catch (Exception e) { }
 else
 nop(); }
 void m115() throws Exception { for (int i = 0; i < 3; i++) {
 try {
 work(); work();
 } catch (Exception e) { }
 }
 nop(); }
 void m116() throws Exception { try {
 work(); work();
 } catch (Exception e) { }



 nop(); }
 void m117() throws Exception { try {
 work(); work();
 }
 catch (Exception e) { }
 nop(); }
 void m118() throws Exception { try {
 work(); work();
 } catch (Exception e) { }
 try {
 work(); work();
 } catch (Exception e) { }
 }
 void m119() throws Exception { try {
 work(); work();
 } catch (final Exception
 e) { }
 nop(); }
 void m120() throws Exception { try {
 work(); work();
 } catch (Exception e)
 { }
 nop(); }
 void m121() throws Exception { try {
 work(); work();
 } catch (Exception e) {
 } nop(); }
 void m122() throws Exception { try { work(); work(); }
 catch (Exception e) {
 }
 }
 void m123() throws Exception { try {
 work(); } catch (Exception e) {
 }
 }
 void m124() throws Exception { try { work();
 } catch (Exception e) {
 }
 }
 void m125() throws Exception { try { work(); work(); } catch (Exception e) {

 }
 }
 void m126() throws Exception { try { work(); work(); } catch (Exception e) {
 f = 1; }
 }
 void m127() throws Exception { synchronized (this) {
 try {
 work(); work();
 } catch (Exception e) { }
 } }
 void m128() throws Exception { synchronized (this) {
 try {
 work(); work();
 } catch (Exception e) { }
 nop();
 } }
 void m129() throws Exception { Runnable r = () -> {
 try {
 work(); work();
 } catch (Exception e) { }
 }; }
 void m130() throws Exception { switch (f) { case 1:
 try {
 work(); work();
 } catch (Exception e) { }
 break;
 case 2:
 nop(); } }
}

