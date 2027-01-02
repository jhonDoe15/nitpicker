package severe;
class A {
  static void sb(int i) throws Exception {}
  void t1() { try { sb(1); } catch (Exception e) {} try { sb(100); } catch (Exception e) {} }
  void t2() { try { sb(100); } catch (Exception e) {} try { sb(1); } catch (Exception e) {} }
  void t3() { try { sb(100); } catch (Exception e) {} try { sb(100); } catch (Exception e) {} }
  void t4() { try { sb(1); } catch (Exception e) {}
    try { sb(100); } catch (Exception e) {} }
  void t5() { try { sb(1); } catch (Exception e) {} try { sb(100); } catch (Exception e) {}
    try { sb(100); } catch (Exception e) {} }
}
