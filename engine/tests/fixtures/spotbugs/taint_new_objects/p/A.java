package p;
import java.util.*;
class A { org.slf4j.Logger l;
static class Own { }
static class Kid extends ArrayList<String> { }
void a() { StringBuilder v = new StringBuilder(); v.append('a'); String.valueOf(v); l.info(v.toString()); }
void b() { StringBuilder v = new StringBuilder(); v.append(1L); String.valueOf(v); l.info(v.toString()); }
void c() { StringBuilder v = new StringBuilder(); v.append(true); String.valueOf(v); l.info(v.toString()); }
void d() { StringBuilder v = new StringBuilder(); v.append((Object) "a"); String.valueOf(v); l.info(v.toString()); }
void e() { StringBuilder v = new StringBuilder(); v.setLength(0); String.valueOf(v); l.info(v.toString()); }
void f() { StringBuilder v = new StringBuilder(); v.insert(0, "a"); String.valueOf(v); l.info(v.toString()); }
void g() { StringBuilder v = new StringBuilder(); v.insert(0, 1); String.valueOf(v); l.info(v.toString()); }
void h() { StringBuilder v = new StringBuilder(); v.deleteCharAt(0); String.valueOf(v); l.info(v.toString()); }
void i() { Own v = new Own(); String.valueOf(v); l.info("{}", v); }
void j() { Kid v = new Kid(); Collections.max(v); l.info("{}", v); }
void k() { HashMap<String,String> v = new HashMap<>(); v.put("a","b"); Collections.unmodifiableMap(v); l.info("{}", v); }
void m() { HashMap<String,String> v = new HashMap<>(); Collections.unmodifiableMap(v); l.info("{}", v); }
void n() { HashMap<String,String> v = new HashMap<>(); v.get("a"); Collections.unmodifiableMap(v); l.info("{}", v); }
void o() { HashMap<String,String> v = new HashMap<>(); v.containsKey("a"); Collections.unmodifiableMap(v); l.info("{}", v); }
void p() { HashMap<String,String> v = new HashMap<>(); v.remove("a"); Collections.unmodifiableMap(v); l.info("{}", v); }
void q() { ArrayList<String> v = new ArrayList<>(); Collections.max((ArrayList<String>) (Object) v); l.info(v.get(0)); }
void r() { ArrayList<String> v = new ArrayList<>(); foo.F.x((ArrayList<String>) (List<String>) v); l.info(v.get(0)); }
void s() { ArrayList<String> v = new ArrayList<>(); v.iterator(); Collections.max(v); l.info(v.get(0)); }
void t() { ArrayList<String> v = new ArrayList<>(); v.remove(0); Collections.max(v); l.info(v.get(0)); }
void u() { ArrayList<String> v = new ArrayList<>(); v.addAll(new ArrayList<>()); Collections.max(v); l.info(v.get(0)); }
void w() { ArrayList<String> v = new ArrayList<>(); v.isEmpty(); Collections.max(v); l.info(v.get(0)); }
void x() { ArrayList<String> v = new ArrayList<>(); v.toArray(); Collections.max(v); l.info(v.get(0)); }
void y() { ArrayList<String> v = new ArrayList<>(); v.get(0); Collections.max(v); l.info(v.get(0)); }
void z() { ArrayList<String> v = new ArrayList<>(); Collections.addAll(v, "a"); Collections.max(v); l.info(v.get(0)); }
void aa() { ArrayList<String> v = new ArrayList<>(); v.add("a"); Collections.addAll(v, "a"); l.info(v.get(0)); }
void ab() { ArrayList<String> v = new ArrayList<>(); for (int i = 0; i < 3; i++) v.add("a" + i); Collections.sort(v); l.info(v.get(0)); }
void ac(boolean z) { Collections.max(z ? new ArrayList<String>() : new ArrayList<String>()); ArrayList<String> v = z ? new ArrayList<>() : new ArrayList<>(); Collections.max(v); l.info(v.get(0)); }
void ad() { l.info(String.valueOf(new StringBuilder())); l.info("{}", Collections.unmodifiableList(new ArrayList<String>())); }
}
