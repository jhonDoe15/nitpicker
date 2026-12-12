package p.b;
public class M {
  static final String K = "k";
  String f; Object of; static String sf;
  String g() { return null; }
  Object h() { return null; }
  boolean lit_lit(String p, Object o, int i) { String c = p; return "x" == "x"; }
  boolean lit_konst(String p, Object o, int i) { String c = p; return "x" == K; }
  boolean lit_sparam(String p, Object o, int i) { String c = p; return "x" == p; }
  boolean lit_oparam(String p, Object o, int i) { String c = p; return "x" == o; }
  boolean lit_sfield(String p, Object o, int i) { String c = p; return "x" == f; }
  boolean lit_ofield(String p, Object o, int i) { String c = p; return "x" == of; }
  boolean lit_call(String p, Object o, int i) { String c = p; return "x" == g(); }
  boolean lit_trim(String p, Object o, int i) { String c = p; return "x" == p.trim(); }
  boolean lit_newstr(String p, Object o, int i) { String c = p; return "x" == new String("y"); }
  boolean lit_intern(String p, Object o, int i) { String c = p; return "x" == p.intern(); }
  boolean lit_concat(String p, Object o, int i) { String c = p; return "x" == (p + "z"); }
  boolean lit_valueof(String p, Object o, int i) { String c = p; return "x" == String.valueOf(i); }
  boolean lit_tostr(String p, Object o, int i) { String c = p; return "x" == o.toString(); }
  boolean lit_ocall(String p, Object o, int i) { String c = p; return "x" == h(); }
  boolean lit_copy(String p, Object o, int i) { String c = p; return "x" == c; }
  boolean lit_ocast(String p, Object o, int i) { String c = p; return "x" == ((Object) p); }
  boolean lit_nul(String p, Object o, int i) { String c = p; return "x" == null; }
  boolean lit_sstatic(String p, Object o, int i) { String c = p; return "x" == sf; }
  boolean lit_cast(String p, Object o, int i) { String c = p; return "x" == ((String) o); }
  boolean konst_lit(String p, Object o, int i) { String c = p; return K == "x"; }
  boolean konst_konst(String p, Object o, int i) { String c = p; return K == K; }
  boolean konst_sparam(String p, Object o, int i) { String c = p; return K == p; }
  boolean konst_oparam(String p, Object o, int i) { String c = p; return K == o; }
  boolean konst_sfield(String p, Object o, int i) { String c = p; return K == f; }
  boolean konst_ofield(String p, Object o, int i) { String c = p; return K == of; }
  boolean konst_call(String p, Object o, int i) { String c = p; return K == g(); }
  boolean konst_trim(String p, Object o, int i) { String c = p; return K == p.trim(); }
  boolean konst_newstr(String p, Object o, int i) { String c = p; return K == new String("y"); }
  boolean konst_intern(String p, Object o, int i) { String c = p; return K == p.intern(); }
  boolean konst_concat(String p, Object o, int i) { String c = p; return K == (p + "z"); }
  boolean konst_valueof(String p, Object o, int i) { String c = p; return K == String.valueOf(i); }
  boolean konst_tostr(String p, Object o, int i) { String c = p; return K == o.toString(); }
  boolean konst_ocall(String p, Object o, int i) { String c = p; return K == h(); }
  boolean konst_copy(String p, Object o, int i) { String c = p; return K == c; }
  boolean konst_ocast(String p, Object o, int i) { String c = p; return K == ((Object) p); }
  boolean konst_nul(String p, Object o, int i) { String c = p; return K == null; }
  boolean konst_sstatic(String p, Object o, int i) { String c = p; return K == sf; }
  boolean konst_cast(String p, Object o, int i) { String c = p; return K == ((String) o); }
  boolean sparam_lit(String p, Object o, int i) { String c = p; return p == "x"; }
  boolean sparam_konst(String p, Object o, int i) { String c = p; return p == K; }
  boolean sparam_sparam(String p, Object o, int i) { String c = p; return p == p; }
  boolean sparam_oparam(String p, Object o, int i) { String c = p; return p == o; }
  boolean sparam_sfield(String p, Object o, int i) { String c = p; return p == f; }
  boolean sparam_ofield(String p, Object o, int i) { String c = p; return p == of; }
  boolean sparam_call(String p, Object o, int i) { String c = p; return p == g(); }
  boolean sparam_trim(String p, Object o, int i) { String c = p; return p == p.trim(); }
  boolean sparam_newstr(String p, Object o, int i) { String c = p; return p == new String("y"); }
  boolean sparam_intern(String p, Object o, int i) { String c = p; return p == p.intern(); }
  boolean sparam_concat(String p, Object o, int i) { String c = p; return p == (p + "z"); }
  boolean sparam_valueof(String p, Object o, int i) { String c = p; return p == String.valueOf(i); }
  boolean sparam_tostr(String p, Object o, int i) { String c = p; return p == o.toString(); }
  boolean sparam_ocall(String p, Object o, int i) { String c = p; return p == h(); }
  boolean sparam_copy(String p, Object o, int i) { String c = p; return p == c; }
  boolean sparam_ocast(String p, Object o, int i) { String c = p; return p == ((Object) p); }
  boolean sparam_nul(String p, Object o, int i) { String c = p; return p == null; }
  boolean sparam_sstatic(String p, Object o, int i) { String c = p; return p == sf; }
  boolean sparam_cast(String p, Object o, int i) { String c = p; return p == ((String) o); }
  boolean oparam_lit(String p, Object o, int i) { String c = p; return o == "x"; }
  boolean oparam_konst(String p, Object o, int i) { String c = p; return o == K; }
  boolean oparam_sparam(String p, Object o, int i) { String c = p; return o == p; }
  boolean oparam_oparam(String p, Object o, int i) { String c = p; return o == o; }
  boolean oparam_sfield(String p, Object o, int i) { String c = p; return o == f; }
  boolean oparam_ofield(String p, Object o, int i) { String c = p; return o == of; }
  boolean oparam_call(String p, Object o, int i) { String c = p; return o == g(); }
  boolean oparam_trim(String p, Object o, int i) { String c = p; return o == p.trim(); }
  boolean oparam_newstr(String p, Object o, int i) { String c = p; return o == new String("y"); }
  boolean oparam_intern(String p, Object o, int i) { String c = p; return o == p.intern(); }
  boolean oparam_concat(String p, Object o, int i) { String c = p; return o == (p + "z"); }
  boolean oparam_valueof(String p, Object o, int i) { String c = p; return o == String.valueOf(i); }
  boolean oparam_tostr(String p, Object o, int i) { String c = p; return o == o.toString(); }
  boolean oparam_ocall(String p, Object o, int i) { String c = p; return o == h(); }
  boolean oparam_copy(String p, Object o, int i) { String c = p; return o == c; }
  boolean oparam_ocast(String p, Object o, int i) { String c = p; return o == ((Object) p); }
  boolean oparam_nul(String p, Object o, int i) { String c = p; return o == null; }
  boolean oparam_sstatic(String p, Object o, int i) { String c = p; return o == sf; }
  boolean oparam_cast(String p, Object o, int i) { String c = p; return o == ((String) o); }
  boolean sfield_lit(String p, Object o, int i) { String c = p; return f == "x"; }
  boolean sfield_konst(String p, Object o, int i) { String c = p; return f == K; }
  boolean sfield_sparam(String p, Object o, int i) { String c = p; return f == p; }
  boolean sfield_oparam(String p, Object o, int i) { String c = p; return f == o; }
  boolean sfield_sfield(String p, Object o, int i) { String c = p; return f == f; }
  boolean sfield_ofield(String p, Object o, int i) { String c = p; return f == of; }
  boolean sfield_call(String p, Object o, int i) { String c = p; return f == g(); }
  boolean sfield_trim(String p, Object o, int i) { String c = p; return f == p.trim(); }
  boolean sfield_newstr(String p, Object o, int i) { String c = p; return f == new String("y"); }
  boolean sfield_intern(String p, Object o, int i) { String c = p; return f == p.intern(); }
  boolean sfield_concat(String p, Object o, int i) { String c = p; return f == (p + "z"); }
  boolean sfield_valueof(String p, Object o, int i) { String c = p; return f == String.valueOf(i); }
  boolean sfield_tostr(String p, Object o, int i) { String c = p; return f == o.toString(); }
  boolean sfield_ocall(String p, Object o, int i) { String c = p; return f == h(); }
  boolean sfield_copy(String p, Object o, int i) { String c = p; return f == c; }
  boolean sfield_ocast(String p, Object o, int i) { String c = p; return f == ((Object) p); }
  boolean sfield_nul(String p, Object o, int i) { String c = p; return f == null; }
  boolean sfield_sstatic(String p, Object o, int i) { String c = p; return f == sf; }
  boolean sfield_cast(String p, Object o, int i) { String c = p; return f == ((String) o); }
  boolean ofield_lit(String p, Object o, int i) { String c = p; return of == "x"; }
  boolean ofield_konst(String p, Object o, int i) { String c = p; return of == K; }
  boolean ofield_sparam(String p, Object o, int i) { String c = p; return of == p; }
  boolean ofield_oparam(String p, Object o, int i) { String c = p; return of == o; }
  boolean ofield_sfield(String p, Object o, int i) { String c = p; return of == f; }
  boolean ofield_ofield(String p, Object o, int i) { String c = p; return of == of; }
  boolean ofield_call(String p, Object o, int i) { String c = p; return of == g(); }
  boolean ofield_trim(String p, Object o, int i) { String c = p; return of == p.trim(); }
  boolean ofield_newstr(String p, Object o, int i) { String c = p; return of == new String("y"); }
  boolean ofield_intern(String p, Object o, int i) { String c = p; return of == p.intern(); }
  boolean ofield_concat(String p, Object o, int i) { String c = p; return of == (p + "z"); }
  boolean ofield_valueof(String p, Object o, int i) { String c = p; return of == String.valueOf(i); }
  boolean ofield_tostr(String p, Object o, int i) { String c = p; return of == o.toString(); }
  boolean ofield_ocall(String p, Object o, int i) { String c = p; return of == h(); }
  boolean ofield_copy(String p, Object o, int i) { String c = p; return of == c; }
  boolean ofield_ocast(String p, Object o, int i) { String c = p; return of == ((Object) p); }
  boolean ofield_nul(String p, Object o, int i) { String c = p; return of == null; }
  boolean ofield_sstatic(String p, Object o, int i) { String c = p; return of == sf; }
  boolean ofield_cast(String p, Object o, int i) { String c = p; return of == ((String) o); }
  boolean call_lit(String p, Object o, int i) { String c = p; return g() == "x"; }
  boolean call_konst(String p, Object o, int i) { String c = p; return g() == K; }
  boolean call_sparam(String p, Object o, int i) { String c = p; return g() == p; }
  boolean call_oparam(String p, Object o, int i) { String c = p; return g() == o; }
  boolean call_sfield(String p, Object o, int i) { String c = p; return g() == f; }
  boolean call_ofield(String p, Object o, int i) { String c = p; return g() == of; }
  boolean call_call(String p, Object o, int i) { String c = p; return g() == g(); }
  boolean call_trim(String p, Object o, int i) { String c = p; return g() == p.trim(); }
  boolean call_newstr(String p, Object o, int i) { String c = p; return g() == new String("y"); }
  boolean call_intern(String p, Object o, int i) { String c = p; return g() == p.intern(); }
  boolean call_concat(String p, Object o, int i) { String c = p; return g() == (p + "z"); }
  boolean call_valueof(String p, Object o, int i) { String c = p; return g() == String.valueOf(i); }
  boolean call_tostr(String p, Object o, int i) { String c = p; return g() == o.toString(); }
  boolean call_ocall(String p, Object o, int i) { String c = p; return g() == h(); }
  boolean call_copy(String p, Object o, int i) { String c = p; return g() == c; }
  boolean call_ocast(String p, Object o, int i) { String c = p; return g() == ((Object) p); }
  boolean call_nul(String p, Object o, int i) { String c = p; return g() == null; }
  boolean call_sstatic(String p, Object o, int i) { String c = p; return g() == sf; }
  boolean call_cast(String p, Object o, int i) { String c = p; return g() == ((String) o); }
  boolean trim_lit(String p, Object o, int i) { String c = p; return p.trim() == "x"; }
  boolean trim_konst(String p, Object o, int i) { String c = p; return p.trim() == K; }
  boolean trim_sparam(String p, Object o, int i) { String c = p; return p.trim() == p; }
  boolean trim_oparam(String p, Object o, int i) { String c = p; return p.trim() == o; }
  boolean trim_sfield(String p, Object o, int i) { String c = p; return p.trim() == f; }
  boolean trim_ofield(String p, Object o, int i) { String c = p; return p.trim() == of; }
  boolean trim_call(String p, Object o, int i) { String c = p; return p.trim() == g(); }
  boolean trim_trim(String p, Object o, int i) { String c = p; return p.trim() == p.trim(); }
  boolean trim_newstr(String p, Object o, int i) { String c = p; return p.trim() == new String("y"); }
  boolean trim_intern(String p, Object o, int i) { String c = p; return p.trim() == p.intern(); }
  boolean trim_concat(String p, Object o, int i) { String c = p; return p.trim() == (p + "z"); }
  boolean trim_valueof(String p, Object o, int i) { String c = p; return p.trim() == String.valueOf(i); }
  boolean trim_tostr(String p, Object o, int i) { String c = p; return p.trim() == o.toString(); }
  boolean trim_ocall(String p, Object o, int i) { String c = p; return p.trim() == h(); }
  boolean trim_copy(String p, Object o, int i) { String c = p; return p.trim() == c; }
  boolean trim_ocast(String p, Object o, int i) { String c = p; return p.trim() == ((Object) p); }
  boolean trim_nul(String p, Object o, int i) { String c = p; return p.trim() == null; }
  boolean trim_sstatic(String p, Object o, int i) { String c = p; return p.trim() == sf; }
  boolean trim_cast(String p, Object o, int i) { String c = p; return p.trim() == ((String) o); }
  boolean newstr_lit(String p, Object o, int i) { String c = p; return new String("y") == "x"; }
  boolean newstr_konst(String p, Object o, int i) { String c = p; return new String("y") == K; }
  boolean newstr_sparam(String p, Object o, int i) { String c = p; return new String("y") == p; }
  boolean newstr_oparam(String p, Object o, int i) { String c = p; return new String("y") == o; }
  boolean newstr_sfield(String p, Object o, int i) { String c = p; return new String("y") == f; }
  boolean newstr_ofield(String p, Object o, int i) { String c = p; return new String("y") == of; }
  boolean newstr_call(String p, Object o, int i) { String c = p; return new String("y") == g(); }
  boolean newstr_trim(String p, Object o, int i) { String c = p; return new String("y") == p.trim(); }
  boolean newstr_newstr(String p, Object o, int i) { String c = p; return new String("y") == new String("y"); }
  boolean newstr_intern(String p, Object o, int i) { String c = p; return new String("y") == p.intern(); }
  boolean newstr_concat(String p, Object o, int i) { String c = p; return new String("y") == (p + "z"); }
  boolean newstr_valueof(String p, Object o, int i) { String c = p; return new String("y") == String.valueOf(i); }
  boolean newstr_tostr(String p, Object o, int i) { String c = p; return new String("y") == o.toString(); }
  boolean newstr_ocall(String p, Object o, int i) { String c = p; return new String("y") == h(); }
  boolean newstr_copy(String p, Object o, int i) { String c = p; return new String("y") == c; }
  boolean newstr_ocast(String p, Object o, int i) { String c = p; return new String("y") == ((Object) p); }
  boolean newstr_nul(String p, Object o, int i) { String c = p; return new String("y") == null; }
  boolean newstr_sstatic(String p, Object o, int i) { String c = p; return new String("y") == sf; }
  boolean newstr_cast(String p, Object o, int i) { String c = p; return new String("y") == ((String) o); }
  boolean intern_lit(String p, Object o, int i) { String c = p; return p.intern() == "x"; }
  boolean intern_konst(String p, Object o, int i) { String c = p; return p.intern() == K; }
  boolean intern_sparam(String p, Object o, int i) { String c = p; return p.intern() == p; }
  boolean intern_oparam(String p, Object o, int i) { String c = p; return p.intern() == o; }
  boolean intern_sfield(String p, Object o, int i) { String c = p; return p.intern() == f; }
  boolean intern_ofield(String p, Object o, int i) { String c = p; return p.intern() == of; }
  boolean intern_call(String p, Object o, int i) { String c = p; return p.intern() == g(); }
  boolean intern_trim(String p, Object o, int i) { String c = p; return p.intern() == p.trim(); }
  boolean intern_newstr(String p, Object o, int i) { String c = p; return p.intern() == new String("y"); }
}
