package p.e;
public class G {
  String f; String g; static String h() { return null; }
  boolean lit_param_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : p; return a == g; }
  boolean lit_param_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : p; return a == o2; }
  boolean lit_param2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : q; return a == g; }
  boolean lit_param2_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : q; return a == o2; }
  boolean lit_dyn_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : p.trim();
    return a == g;
  }
  boolean lit_dyn_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : p.trim();
    return a == o2;
  }
  boolean lit_dyn2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : q.trim();
    return a == g;
  }
  boolean lit_dyn2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : q.trim();
    return a == o2;
  }
  boolean lit_plain_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : f; return a == g; }
  boolean lit_plain_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : f; return a == o2; }
  boolean lit_plain2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : h(); return a == g; }
  boolean lit_plain2_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : h(); return a == o2; }
  boolean lit_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : p.intern();
    return a == g;
  }
  boolean lit_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? "x" : p.intern();
    return a == o2;
  }
  boolean lit_nul_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : null; return a == g; }
  boolean lit_nul_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? "x" : null; return a == o2; }
  boolean lit_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? "x" : o; return a == g; }
  boolean lit_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? "x" : o; return a == o2; }
  boolean param_param2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : q; return a == g; }
  boolean param_param2_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : q; return a == o2; }
  boolean param_dyn_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : p.trim();
    return a == g;
  }
  boolean param_dyn_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : p.trim();
    return a == o2;
  }
  boolean param_dyn2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : q.trim();
    return a == g;
  }
  boolean param_dyn2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : q.trim();
    return a == o2;
  }
  boolean param_plain_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : f; return a == g; }
  boolean param_plain_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : f; return a == o2; }
  boolean param_plain2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : h(); return a == g; }
  boolean param_plain2_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : h(); return a == o2; }
  boolean param_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : p.intern();
    return a == g;
  }
  boolean param_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p : p.intern();
    return a == o2;
  }
  boolean param_nul_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : null; return a == g; }
  boolean param_nul_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? p : null; return a == o2; }
  boolean param_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? p : o; return a == g; }
  boolean param_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? p : o; return a == o2; }
  boolean param2_dyn_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : p.trim();
    return a == g;
  }
  boolean param2_dyn_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : p.trim();
    return a == o2;
  }
  boolean param2_dyn2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : q.trim();
    return a == g;
  }
  boolean param2_dyn2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : q.trim();
    return a == o2;
  }
  boolean param2_plain_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? q : f; return a == g; }
  boolean param2_plain_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? q : f; return a == o2; }
  boolean param2_plain2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? q : h(); return a == g; }
  boolean param2_plain2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : h();
    return a == o2;
  }
  boolean param2_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : p.intern();
    return a == g;
  }
  boolean param2_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q : p.intern();
    return a == o2;
  }
  boolean param2_nul_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? q : null; return a == g; }
  boolean param2_nul_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? q : null; return a == o2; }
  boolean param2_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? q : o; return a == g; }
  boolean param2_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? q : o; return a == o2; }
  boolean dyn_dyn2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : q.trim();
    return a == g;
  }
  boolean dyn_dyn2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : q.trim();
    return a == o2;
  }
  boolean dyn_plain_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : f;
    return a == g;
  }
  boolean dyn_plain_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : f;
    return a == o2;
  }
  boolean dyn_plain2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : h();
    return a == g;
  }
  boolean dyn_plain2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : h();
    return a == o2;
  }
  boolean dyn_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : p.intern();
    return a == g;
  }
  boolean dyn_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : p.intern();
    return a == o2;
  }
  boolean dyn_nul_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : null;
    return a == g;
  }
  boolean dyn_nul_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.trim() : null;
    return a == o2;
  }
  boolean dyn_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? p.trim() : o; return a == g; }
  boolean dyn_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? p.trim() : o; return a == o2; }
  boolean dyn2_plain_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : f;
    return a == g;
  }
  boolean dyn2_plain_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : f;
    return a == o2;
  }
  boolean dyn2_plain2_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : h();
    return a == g;
  }
  boolean dyn2_plain2_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : h();
    return a == o2;
  }
  boolean dyn2_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : p.intern();
    return a == g;
  }
  boolean dyn2_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : p.intern();
    return a == o2;
  }
  boolean dyn2_nul_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : null;
    return a == g;
  }
  boolean dyn2_nul_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? q.trim() : null;
    return a == o2;
  }
  boolean dyn2_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? q.trim() : o; return a == g; }
  boolean dyn2_obj_o(boolean c, String p, String q, Object o, Object o2)  {
    Object a = c ? q.trim() : o;
    return a == o2;
  }
  boolean plain_plain2_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? f : h(); return a == g; }
  boolean plain_plain2_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? f : h(); return a == o2; }
  boolean plain_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? f : p.intern();
    return a == g;
  }
  boolean plain_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? f : p.intern();
    return a == o2;
  }
  boolean plain_nul_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? f : null; return a == g; }
  boolean plain_nul_o(boolean c, String p, String q, Object o, Object o2) { String a = c ? f : null; return a == o2; }
  boolean plain_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? f : o; return a == g; }
  boolean plain_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? f : o; return a == o2; }
  boolean plain2_intern_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? h() : p.intern();
    return a == g;
  }
  boolean plain2_intern_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? h() : p.intern();
    return a == o2;
  }
  boolean plain2_nul_g(boolean c, String p, String q, Object o, Object o2) { String a = c ? h() : null; return a == g; }
  boolean plain2_nul_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? h() : null;
    return a == o2;
  }
  boolean plain2_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? h() : o; return a == g; }
  boolean plain2_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? h() : o; return a == o2; }
  boolean intern_nul_g(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.intern() : null;
    return a == g;
  }
  boolean intern_nul_o(boolean c, String p, String q, Object o, Object o2)  {
    String a = c ? p.intern() : null;
    return a == o2;
  }
  boolean intern_obj_g(boolean c, String p, String q, Object o, Object o2)  {
    Object a = c ? p.intern() : o;
    return a == g;
  }
  boolean intern_obj_o(boolean c, String p, String q, Object o, Object o2)  {
    Object a = c ? p.intern() : o;
    return a == o2;
  }
  boolean nul_obj_g(boolean c, String p, String q, Object o, Object o2) { Object a = c ? null : o; return a == g; }
  boolean nul_obj_o(boolean c, String p, String q, Object o, Object o2) { Object a = c ? null : o; return a == o2; }
}
