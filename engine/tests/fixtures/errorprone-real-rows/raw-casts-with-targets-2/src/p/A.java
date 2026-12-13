package p;
import java.util.*;
public class A {
  Object a1(Object o, boolean b){ if (o instanceof List) { List l = b ? (List) o : null; return l; } return null; }
  Object a2(Object o, boolean b){ if (o instanceof List) { List l = b ? null : (List) o; return l; } return null; }
  Object a3(Object o, boolean b){ if (o instanceof List) { Object l = b ? (List) o : null; return l; } return null; }
  Object a4(Object o, boolean b){ if (o instanceof List) { return b ? (List) o : null; } return null; }
  Object a5(Object o, boolean b){ if (o instanceof List) { return b ? null : (List) o; } return null; }
  Object a6(Object o, boolean b){ if (o instanceof List) { List l; l = b ? (List) o : null; return l; } return null; }
  Object a7(Object o, boolean b){ if (o instanceof List) { foo(b ? (List) o : null); } return null; }
  Object a8(Object o, boolean b){ if (o instanceof List) { foo(b ? null : (List) o); } return null; }
  Object a9(Object o, boolean b){ if (o instanceof List) { var l = b ? (List) o : null; return l; } return null; }
  Object b1(Object o, boolean b){ if (o instanceof List) { List l = b ? (List) o : (List) o; return l; } return null; }
  Object b2(Object o, boolean b){ if (o instanceof List) { List l = (b) ? ((List) o) : null; return l; } return null; }
  Object b3(Object o, boolean b){ if (o instanceof List) { for (Object e : b ? (List) o : null) {} } return null; }
  Object b4(Object o, boolean b){ if (o instanceof List) { return (b ? (List) o : null).size(); } return null; }
  Object b5(Object o, boolean b){ if (o instanceof List) { return (b ? (List) o : (List) o).size(); } return null; }
  Object b6(Object o, boolean b){ if (o instanceof Map) { Map l = b ? (Map) o : null; return l; } return null; }
  Object b7(Object o, boolean b){ if (o instanceof Map) { return b ? (Map) o : null; } return null; }
  Object b8(Object o, boolean b){ if (o instanceof Map) { return b ? (Map) o : (Map) o; } return null; }
  void foo(Object o){}
}
