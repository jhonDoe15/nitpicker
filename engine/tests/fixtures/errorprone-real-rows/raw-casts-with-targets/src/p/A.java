package p;
import java.util.*;
public class A {
  Object a(Object o, boolean b){ if (o instanceof List) { List l = b ? (List) o : null; return l; } return null; }
  Object b(Object o, boolean b){ if (o instanceof List) { return b ? null : (List) o; } return null; }
  Object c(Object o, boolean b){ if (o instanceof List) { return ((List) o).size(); } return null; }
  Object d(Object o, boolean b){ if (o instanceof List) { return b ? (((List) o)) : null; } return null; }
  Object e(Object o, boolean b){ if (o instanceof List) { List l = (List) o; return b ? l : null; } return null; }
  Object f(Object o, boolean b){ if (o instanceof Map) { return (b) ? 1 : ((Map) o); } return null; }
  Object g(Object o, boolean b){ if (o instanceof List<?>) { return b ? (List<?>) o : null; } return null; }
  Object h(Object o, boolean b){ if ((o instanceof List) && b) { Object r = b ? (List) o : (List) o; return r; } return null; }
  Object i(Object o, boolean b){ if (o instanceof Map && ((Map) o).isEmpty()) { return 1; } return b ? (Map) o : null; }
  int j(Object o, boolean b){ if (o instanceof List) { return (b ? (List) o : null).size(); } return 0; }
}
