package twice;
import java.io.*;
class A {
  static void a() throws IOException {} static void b(int i) throws IOException {} static void v() {}
  void p32() { try { a(); } catch (IOException e) {} try { b(100); } catch (IOException e) {} }
  void p332() { try { a(); } catch (IOException e) {} try { a(); } catch (IOException e) {} try { b(100); } catch (IOException e) {} }
  void p23() { try { b(100); } catch (IOException e) {} try { a(); } catch (IOException e) {} }
  void p34() { try { b(100); } catch (Exception e) {} try { a(); } catch (IOException e) {} }
  void q32() { try { b(100); } catch (IOException e) { 
     }
    } 
  void q42() { try { a(); } catch (IOException e) {
     }
     try { b(100); } catch (IOException e) {} }
  void q3n2() { try { new FileInputStream("a"); } catch (FileNotFoundException e) {} try { b(100); } catch (IOException e) {} }
  void q22() { try { b(100); } catch (IOException e) {} 
    try { b(100); } catch (IOException e) {} }
  void q21() { try { b(100); } catch (IOException e) {} 
    try { b(100); } catch (Exception e) {} }
  void q22e() { try { a(b1()); } catch (Exception e) {} 
    try { b(100); } catch (Exception e) {} }
  static int b1() { return 1; } static void a(int i) {}
  static void c0() throws Exception {}
  void r21() { try { c0(); } catch (Exception e) {} 
    try { b(100); } catch (Exception e) {} }
  void r31() { try { b(100); } catch (Exception e) {
      }

    try { b(100); } catch (Exception e) {} }
  void r321() { try { b(100); } catch (Exception e) {
      }

    try { c0(); } catch (Exception e) {}
    try { b(100); } catch (Exception e) {} }
  void r32() { try { b(100); } catch (Exception e) {
      }

    try { c0(); } catch (Exception e) {}
    v(); }
  void r322() { try { b(100); } catch (Exception e) {
      }

    try { c0(); } catch (Exception e) {}
    try { c0(); } catch (Exception e) {}
    v(); }
}
