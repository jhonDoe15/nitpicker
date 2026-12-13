package p;
import java.io.*;
public class A {
  static class P { P() throws IOException {} P(int i) {} }
  static class Q extends P { Q() throws IOException { } }
  static class R extends P { R() throws IOException { int x = 1; } }
  static class S extends P { S() throws IOException, FileNotFoundException { } }
  static class T extends P { T() throws Exception { } }
  static class U extends P { U() throws IOException { super(1); } }
  static class V extends P { V() throws IOException { this(1); } V(int i) throws IOException { } }
  static class W extends P { W() throws IOException { ; } }
  static class X extends P { X() throws IOException { // c
  } }
  static class Y { Y() throws IOException {} }
  static class Z extends Y { Z() throws IOException { new Object(); } }
  enum E { X; E() {} }
  record Rec(int a) { Rec { } }
  static class AA extends P { AA() throws IOException { } AA(int i) throws IOException { super(i); } }
  static class Inner { class II extends P { II() throws IOException {} } }
  static class BB extends P { { } BB() throws IOException {} }
  static class CC<X extends Exception> { CC() throws X {} }
  static class DD extends CC<IOException> { DD() throws IOException {} }
  static class EE extends CC<RuntimeException> { EE() throws Exception {} }
  static class FF extends java.io.FileInputStream { FF() throws IOException { super("a"); } }
  static class GG extends java.util.zip.GZIPInputStream { GG() throws IOException { super(null); } }
}
