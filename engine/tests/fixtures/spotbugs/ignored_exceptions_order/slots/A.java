package slots;
import java.io.*;
class A {
  int f;
  void a() throws IOException {} void b(int i) throws IOException {}
  static void sa() throws IOException {} static void sb(int i) throws IOException {}
  void t1() {
    try { a(); } catch (IOException e) {}
    try { b(1); } catch (IOException e) {}
    f++; }
  void t2() {
    try { a(); } catch (IOException e) {}
    try { b(1); } catch (IOException e) {}
  }
  void t3() {
    try { a(); } catch (IOException e) {}
    try { b(1); } catch (IOException e) {} }
  void t4() {
    try { sa(); } catch (IOException e) {}
    try { sb(100); } catch (IOException e) {} }
  void t5() {
    try { sa(); } catch (IOException e) {}
    try { b(1); } catch (IOException e) {} }
  void t6() {
    try { a(); } catch (IOException e) {}
    try { sb(100); } catch (IOException e) {} }
  void t7() {
    try { sb(1); } catch (IOException e) {}
    try { sb(100); } catch (IOException e) {} }
  static void t8() {
    try { sb(1); } catch (IOException e) {}
    try { sb(100); } catch (IOException e) {} }
}
