package c8;
import java.io.*;
class T {
  void a(InputStream i) {
    try { i.close(); i.read(); }
    catch (IOException e) { }
    catch (RuntimeException e) { }
  }
  void b(InputStream i) {
    try { i.close(); i.read(); } catch (IOException e) { }
    catch (RuntimeException e) { }
  }
  void c(InputStream i) {
    try { i.close(); i.read();
    } catch (IOException e) { } catch (RuntimeException e) { }
  }
  void d(InputStream i) {
    try {
      i.close(); i.read();
    } catch (IOException e) {
    } catch (RuntimeException e) { }
  }
  void e(InputStream i) {
    try {
      i.close(); i.read();
    } catch (IOException e) { } catch (RuntimeException e) {
      i.hashCode();
      i.hashCode();
    }
  }
  void f(InputStream i) {
    try {
      i.close(); i.read();
    } catch (FileNotFoundException e) { throw new RuntimeException(e);
    } catch (IOException e) {
    } catch (Exception e) {
      i.hashCode();
      i.hashCode();
    }
  }
  void g(InputStream i) {
    try {
      i.close(); i.read();
    } catch (FileNotFoundException e) { i.hashCode();
    } catch (IOException e) {
    } catch (Exception e) {
    }
    i.hashCode();
  }
}
