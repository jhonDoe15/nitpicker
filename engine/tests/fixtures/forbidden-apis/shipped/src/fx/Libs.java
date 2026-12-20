package fx;
public class Libs {
  Object a() { return lib.LibDate.make(); }
  long b(lib.LibDate d) { return d.getTime(); }
  void c() { lib.Gone.hi(); }
  static class Sub extends lib.LibDate {}
}
interface Marker { default Object when() { return new java.util.Date(); } }
enum Color { RED { Object when() { return new java.util.Date(); } }; Object when() { return null; } }
