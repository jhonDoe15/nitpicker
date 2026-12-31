package s;
import java.io.*;
import java.util.*;
class Hi {
  int count; String name; protected List<String> items; static int total; InputStream in; private int[] data;
  int d1() { try { return in.read(); } catch (Exception e) { return 0; } }
  int d2() { try { return in.read(); } catch (Exception e) { } return 0; }
  int d3() { try { in.read(); } catch (Exception e) { return 1; } finally { System.gc(); } return 0; }
  @SuppressWarnings("finally") int d4() throws Exception { try { in.read(); in.read(); throw new Exception("a"); } catch (Exception e) { return 1; } finally { return 2; } }
  void d5() { for (;;) { try { in.read(); in.read(); } catch (Exception e) { break; } } }
  void d6() { for (int i = 0; i < 9; i++) { try { in.read(); in.read(); } catch (Exception e) { continue; } System.gc(); } }
  void d7() { try { in.read(); in.read(); in.read(); return; } catch (Exception e) { } }
  void d8() { try { throw new Exception("x"); } catch (Exception e) { } }
  int d9() { try { throw new IOException("x"); } catch (IOException e) { return 2; } }
  void d10() { try { throw new Exception("x"); } catch (Exception e) { return; } }
  void d11() { try { System.exit(1); } catch (Exception e) { } }
  void d12() { try { in.close(); } catch (Error e) { } catch (IOException e) { } }
  void d13() { try { in.read(); in.read(); } catch (Throwable e) { } }
  int m1() { int count = 3; count++; return count; }
  int m2(int count) { return count; }
  String m3() { String name = "x"; System.out.println(name); return name; }
  int m4() { int c = this.count; int count = c + 1; return count + this.count; }
  List<String> m5() { List<String> items = new ArrayList<>(); items.add("a"); return items; }
  void m6() { int total = 4; total += 2; System.out.println(total + Hi.total); }
  int m7() { int[] data = new int[3]; data[0] = 1; return data.length + this.data.length; }
  void m8() { for (int count = 0; count < 3; count++) { System.out.println(count); } }
}
class Hj extends Hi { List<String> m9() { List<String> items = new ArrayList<>(); items.add("b"); return items; } int m10() { int count = 2; count++; return count + super.count; } }
