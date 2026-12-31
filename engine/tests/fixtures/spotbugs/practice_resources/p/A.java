package p;
public class A {
 static final String NA = "/a", NR = "a";
 public static class LitS { Object a(String x) { return getClass().getResource("a"); } }
 public static class LitO { Object a(String x) { return getClass().getResource("a"); } }
 public static class LitSO { Object a(String x) { return getClass().getResource("a"); } }
 public static class AbsS { Object a(String x) { return getClass().getResource("/a"); } }
 public static class AbsO { Object a(String x) { return getClass().getResource("/a"); } }
 public static class AbsSO { Object a(String x) { return getClass().getResource("/a"); } }
 public static class StrS { Object a(String x) { return getClass().getResourceAsStream("a"); } }
 public static class StrO { Object a(String x) { return getClass().getResourceAsStream("a"); } }
 public static class StrSO { Object a(String x) { return getClass().getResourceAsStream("a"); } }
 public static class StrAbsS { Object a(String x) { return getClass().getResourceAsStream("/a"); } }
 public static class StrAbsO { Object a(String x) { return getClass().getResourceAsStream("/a"); } }
 public static class StrAbsSO { Object a(String x) { return getClass().getResourceAsStream("/a"); } }
 public static class VarS { Object a(String x) { return getClass().getResource(x); } }
 public static class VarO { Object a(String x) { return getClass().getResource(x); } }
 public static class VarSO { Object a(String x) { return getClass().getResource(x); } }
 public static class CatS { Object a(String x) { return getClass().getResource("a" + x); } }
 public static class CatO { Object a(String x) { return getClass().getResource("a" + x); } }
 public static class CatSO { Object a(String x) { return getClass().getResource("a" + x); } }
 public static class CatAbsS { Object a(String x) { return getClass().getResource("/a" + x); } }
 public static class CatAbsO { Object a(String x) { return getClass().getResource("/a" + x); } }
 public static class CatAbsSO { Object a(String x) { return getClass().getResource("/a" + x); } }
 public static class ConS { Object a(String x) { return getClass().getResource(NA); } }
 public static class ConO { Object a(String x) { return getClass().getResource(NA); } }
 public static class ConSO { Object a(String x) { return getClass().getResource(NA); } }
 public static class ConRelS { Object a(String x) { return getClass().getResource(NR); } }
 public static class ConRelO { Object a(String x) { return getClass().getResource(NR); } }
 public static class ConRelSO { Object a(String x) { return getClass().getResource(NR); } }
 public static class LocS { Object a(String x) { Class<?> c = getClass(); String y = "a"; return c.getResource(y); } }
 public static class LocO { Object a(String x) { Class<?> c = getClass(); String y = "a"; return c.getResource(y); } }
 public static class LocSO { Object a(String x) { Class<?> c = getClass(); String y = "a"; return c.getResource(y); } }
 public static class TwoAbsRel { Object a() { return getClass().getResource("/a"); } Object b() { return getClass().getResource("a"); } }
 public static class TwoRel { Object a() { getClass().getResource("a"); return getClass().getResource("b"); } Object b() { return getClass().getResource("a"); } }
 public static class Grand { Object a() { return getClass().getResource("a"); } }
 public static class Mid extends Grand { }
 public static class Bare { Object a() { return getResource("a"); } Object getResource(String x) { return null; } }
 public static class AnonSub { Object a() { return getClass().getResource("a"); } }
 public static class Ctor { Ctor() { getClass().getResource("a"); } }
 public static class Lam { Runnable a() { return () -> getClass().getResource("a"); } }
 public static class Mul { Object a() {
    return getClass()
       .getResource(
        "a"); } }
}
