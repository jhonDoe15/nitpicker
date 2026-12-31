package s;
import java.io.*;
class Dk { boolean stop; InputStream i;
  void h01() { for (;;) { try { if (stop) return; throw new IllegalStateException(); } catch (IllegalStateException e) {
    try { i.read(); } catch (IOException q) { }
  } } }
  void h02() { for (;;) { try { return; } catch (IllegalStateException e) {
    try { i.read(); } catch (IOException q) { } } } }
  void h03() { try { return; } catch (IllegalStateException e) {
    try { i.read(); } catch (IOException q) { }
    } catch (IllegalArgumentException e) { hashCode(); }
    System.gc();
  }
  void h04() { try { return; } catch (IllegalStateException e) {
    try { i.read(); } catch (IOException q) { } } catch (IllegalArgumentException e) { hashCode(); }
    System.gc();
  }
  void h05() { while (!stop) {
    try { i.read(); } catch (IOException q) {
    } } }
  void h06() { while (!stop) {
    try { i.read(); } catch (IOException q) { }
    } }
  void h07() { while (!stop) {
    try { i.read(); } catch (IOException q) {

    } } }
  void h08() { try {
    try { i.read(); } catch (IOException q) { }
    } catch (IllegalStateException e) { hashCode(); }
    System.gc();
  }
  void h09() { try {
    try { i.read(); } catch (IOException q) { } } catch (IllegalStateException e) { hashCode(); }
    System.gc();
  }
  void h10() { try {
    try { i.read(); } catch (IOException q) {
    } } catch (IllegalStateException e) { hashCode(); }
    System.gc();
  }
}
