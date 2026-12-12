package p.f;
public class G {
  String f; String g;
  boolean t_lit_param(boolean c, String p, Object o) { String a = c ? "x" : p; return a == g; }
  boolean i_lit_param(boolean c, String p, Object o) { String a = "x"; if (c) a = p; return a == g; }
  boolean t_lit_dyn(boolean c, String p, Object o) { String a = c ? "x" : p.trim(); return a == g; }
  boolean i_lit_dyn(boolean c, String p, Object o) { String a = "x"; if (c) a = p.trim(); return a == g; }
  boolean t_lit_plain(boolean c, String p, Object o) { String a = c ? "x" : f; return a == g; }
  boolean i_lit_plain(boolean c, String p, Object o) { String a = "x"; if (c) a = f; return a == g; }
  boolean t_lit_intern(boolean c, String p, Object o) { String a = c ? "x" : p.intern(); return a == g; }
  boolean i_lit_intern(boolean c, String p, Object o) { String a = "x"; if (c) a = p.intern(); return a == g; }
  boolean t_lit_nul(boolean c, String p, Object o) { String a = c ? "x" : null; return a == g; }
  boolean i_lit_nul(boolean c, String p, Object o) { String a = "x"; if (c) a = null; return a == g; }
  boolean t_lit_obj(boolean c, String p, Object o) { Object a = c ? "x" : o; return a == g; }
  boolean i_lit_obj(boolean c, String p, Object o) { Object a = "x"; if (c) a = o; return a == g; }
  boolean t_param_lit(boolean c, String p, Object o) { String a = c ? p : "x"; return a == g; }
  boolean i_param_lit(boolean c, String p, Object o) { String a = p; if (c) a = "x"; return a == g; }
  boolean t_param_dyn(boolean c, String p, Object o) { String a = c ? p : p.trim(); return a == g; }
  boolean i_param_dyn(boolean c, String p, Object o) { String a = p; if (c) a = p.trim(); return a == g; }
  boolean t_param_plain(boolean c, String p, Object o) { String a = c ? p : f; return a == g; }
  boolean i_param_plain(boolean c, String p, Object o) { String a = p; if (c) a = f; return a == g; }
  boolean t_param_intern(boolean c, String p, Object o) { String a = c ? p : p.intern(); return a == g; }
  boolean i_param_intern(boolean c, String p, Object o) { String a = p; if (c) a = p.intern(); return a == g; }
  boolean t_param_nul(boolean c, String p, Object o) { String a = c ? p : null; return a == g; }
  boolean i_param_nul(boolean c, String p, Object o) { String a = p; if (c) a = null; return a == g; }
  boolean t_param_obj(boolean c, String p, Object o) { Object a = c ? p : o; return a == g; }
  boolean i_param_obj(boolean c, String p, Object o) { Object a = p; if (c) a = o; return a == g; }
  boolean t_dyn_lit(boolean c, String p, Object o) { String a = c ? p.trim() : "x"; return a == g; }
  boolean i_dyn_lit(boolean c, String p, Object o) { String a = p.trim(); if (c) a = "x"; return a == g; }
  boolean t_dyn_param(boolean c, String p, Object o) { String a = c ? p.trim() : p; return a == g; }
  boolean i_dyn_param(boolean c, String p, Object o) { String a = p.trim(); if (c) a = p; return a == g; }
  boolean t_dyn_plain(boolean c, String p, Object o) { String a = c ? p.trim() : f; return a == g; }
  boolean i_dyn_plain(boolean c, String p, Object o) { String a = p.trim(); if (c) a = f; return a == g; }
  boolean t_dyn_intern(boolean c, String p, Object o) { String a = c ? p.trim() : p.intern(); return a == g; }
  boolean i_dyn_intern(boolean c, String p, Object o) { String a = p.trim(); if (c) a = p.intern(); return a == g; }
  boolean t_dyn_nul(boolean c, String p, Object o) { String a = c ? p.trim() : null; return a == g; }
  boolean i_dyn_nul(boolean c, String p, Object o) { String a = p.trim(); if (c) a = null; return a == g; }
  boolean t_dyn_obj(boolean c, String p, Object o) { Object a = c ? p.trim() : o; return a == g; }
  boolean i_dyn_obj(boolean c, String p, Object o) { Object a = p.trim(); if (c) a = o; return a == g; }
  boolean t_plain_lit(boolean c, String p, Object o) { String a = c ? f : "x"; return a == g; }
  boolean i_plain_lit(boolean c, String p, Object o) { String a = f; if (c) a = "x"; return a == g; }
  boolean t_plain_param(boolean c, String p, Object o) { String a = c ? f : p; return a == g; }
  boolean i_plain_param(boolean c, String p, Object o) { String a = f; if (c) a = p; return a == g; }
  boolean t_plain_dyn(boolean c, String p, Object o) { String a = c ? f : p.trim(); return a == g; }
  boolean i_plain_dyn(boolean c, String p, Object o) { String a = f; if (c) a = p.trim(); return a == g; }
  boolean t_plain_intern(boolean c, String p, Object o) { String a = c ? f : p.intern(); return a == g; }
  boolean i_plain_intern(boolean c, String p, Object o) { String a = f; if (c) a = p.intern(); return a == g; }
  boolean t_plain_nul(boolean c, String p, Object o) { String a = c ? f : null; return a == g; }
  boolean i_plain_nul(boolean c, String p, Object o) { String a = f; if (c) a = null; return a == g; }
  boolean t_plain_obj(boolean c, String p, Object o) { Object a = c ? f : o; return a == g; }
  boolean i_plain_obj(boolean c, String p, Object o) { Object a = f; if (c) a = o; return a == g; }
  boolean t_intern_lit(boolean c, String p, Object o) { String a = c ? p.intern() : "x"; return a == g; }
  boolean i_intern_lit(boolean c, String p, Object o) { String a = p.intern(); if (c) a = "x"; return a == g; }
  boolean t_intern_param(boolean c, String p, Object o) { String a = c ? p.intern() : p; return a == g; }
  boolean i_intern_param(boolean c, String p, Object o) { String a = p.intern(); if (c) a = p; return a == g; }
  boolean t_intern_dyn(boolean c, String p, Object o) { String a = c ? p.intern() : p.trim(); return a == g; }
  boolean i_intern_dyn(boolean c, String p, Object o) { String a = p.intern(); if (c) a = p.trim(); return a == g; }
  boolean t_intern_plain(boolean c, String p, Object o) { String a = c ? p.intern() : f; return a == g; }
  boolean i_intern_plain(boolean c, String p, Object o) { String a = p.intern(); if (c) a = f; return a == g; }
  boolean t_intern_nul(boolean c, String p, Object o) { String a = c ? p.intern() : null; return a == g; }
  boolean i_intern_nul(boolean c, String p, Object o) { String a = p.intern(); if (c) a = null; return a == g; }
  boolean t_intern_obj(boolean c, String p, Object o) { Object a = c ? p.intern() : o; return a == g; }
  boolean i_intern_obj(boolean c, String p, Object o) { Object a = p.intern(); if (c) a = o; return a == g; }
  boolean t_nul_lit(boolean c, String p, Object o) { String a = c ? null : "x"; return a == g; }
  boolean i_nul_lit(boolean c, String p, Object o) { String a = null; if (c) a = "x"; return a == g; }
  boolean t_nul_param(boolean c, String p, Object o) { String a = c ? null : p; return a == g; }
  boolean i_nul_param(boolean c, String p, Object o) { String a = null; if (c) a = p; return a == g; }
  boolean t_nul_dyn(boolean c, String p, Object o) { String a = c ? null : p.trim(); return a == g; }
  boolean i_nul_dyn(boolean c, String p, Object o) { String a = null; if (c) a = p.trim(); return a == g; }
  boolean t_nul_plain(boolean c, String p, Object o) { String a = c ? null : f; return a == g; }
  boolean i_nul_plain(boolean c, String p, Object o) { String a = null; if (c) a = f; return a == g; }
  boolean t_nul_intern(boolean c, String p, Object o) { String a = c ? null : p.intern(); return a == g; }
  boolean i_nul_intern(boolean c, String p, Object o) { String a = null; if (c) a = p.intern(); return a == g; }
  boolean t_nul_obj(boolean c, String p, Object o) { Object a = c ? null : o; return a == g; }
  boolean i_nul_obj(boolean c, String p, Object o) { Object a = null; if (c) a = o; return a == g; }
  boolean t_obj_lit(boolean c, String p, Object o) { Object a = c ? o : "x"; return a == g; }
  boolean i_obj_lit(boolean c, String p, Object o) { Object a = o; if (c) a = "x"; return a == g; }
  boolean t_obj_param(boolean c, String p, Object o) { Object a = c ? o : p; return a == g; }
  boolean i_obj_param(boolean c, String p, Object o) { Object a = o; if (c) a = p; return a == g; }
  boolean t_obj_dyn(boolean c, String p, Object o) { Object a = c ? o : p.trim(); return a == g; }
  boolean i_obj_dyn(boolean c, String p, Object o) { Object a = o; if (c) a = p.trim(); return a == g; }
  boolean t_obj_plain(boolean c, String p, Object o) { Object a = c ? o : f; return a == g; }
  boolean i_obj_plain(boolean c, String p, Object o) { Object a = o; if (c) a = f; return a == g; }
  boolean t_obj_intern(boolean c, String p, Object o) { Object a = c ? o : p.intern(); return a == g; }
  boolean i_obj_intern(boolean c, String p, Object o) { Object a = o; if (c) a = p.intern(); return a == g; }
  boolean t_obj_nul(boolean c, String p, Object o) { Object a = c ? o : null; return a == g; }
  boolean i_obj_nul(boolean c, String p, Object o) { Object a = o; if (c) a = null; return a == g; }
}
