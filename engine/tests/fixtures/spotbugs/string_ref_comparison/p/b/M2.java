package p.b;
public class M2 {
  static final String K = "k";
  String f; Object of; static String sf;
  String g() { return null; }
  Object h() { return null; }
  boolean intern_intern(String p, Object o, int i) { String c = p; return p.intern() == p.intern(); }
  boolean intern_concat(String p, Object o, int i) { String c = p; return p.intern() == (p + "z"); }
  boolean intern_valueof(String p, Object o, int i) { String c = p; return p.intern() == String.valueOf(i); }
  boolean intern_tostr(String p, Object o, int i) { String c = p; return p.intern() == o.toString(); }
  boolean intern_ocall(String p, Object o, int i) { String c = p; return p.intern() == h(); }
  boolean intern_copy(String p, Object o, int i) { String c = p; return p.intern() == c; }
  boolean intern_ocast(String p, Object o, int i) { String c = p; return p.intern() == ((Object) p); }
  boolean intern_nul(String p, Object o, int i) { String c = p; return p.intern() == null; }
  boolean intern_sstatic(String p, Object o, int i) { String c = p; return p.intern() == sf; }
  boolean intern_cast(String p, Object o, int i) { String c = p; return p.intern() == ((String) o); }
  boolean concat_lit(String p, Object o, int i) { String c = p; return (p + "z") == "x"; }
  boolean concat_konst(String p, Object o, int i) { String c = p; return (p + "z") == K; }
  boolean concat_sparam(String p, Object o, int i) { String c = p; return (p + "z") == p; }
  boolean concat_oparam(String p, Object o, int i) { String c = p; return (p + "z") == o; }
  boolean concat_sfield(String p, Object o, int i) { String c = p; return (p + "z") == f; }
  boolean concat_ofield(String p, Object o, int i) { String c = p; return (p + "z") == of; }
  boolean concat_call(String p, Object o, int i) { String c = p; return (p + "z") == g(); }
  boolean concat_trim(String p, Object o, int i) { String c = p; return (p + "z") == p.trim(); }
  boolean concat_newstr(String p, Object o, int i) { String c = p; return (p + "z") == new String("y"); }
  boolean concat_intern(String p, Object o, int i) { String c = p; return (p + "z") == p.intern(); }
  boolean concat_concat(String p, Object o, int i) { String c = p; return (p + "z") == (p + "z"); }
  boolean concat_valueof(String p, Object o, int i) { String c = p; return (p + "z") == String.valueOf(i); }
  boolean concat_tostr(String p, Object o, int i) { String c = p; return (p + "z") == o.toString(); }
  boolean concat_ocall(String p, Object o, int i) { String c = p; return (p + "z") == h(); }
  boolean concat_copy(String p, Object o, int i) { String c = p; return (p + "z") == c; }
  boolean concat_ocast(String p, Object o, int i) { String c = p; return (p + "z") == ((Object) p); }
  boolean concat_nul(String p, Object o, int i) { String c = p; return (p + "z") == null; }
  boolean concat_sstatic(String p, Object o, int i) { String c = p; return (p + "z") == sf; }
  boolean concat_cast(String p, Object o, int i) { String c = p; return (p + "z") == ((String) o); }
  boolean valueof_lit(String p, Object o, int i) { String c = p; return String.valueOf(i) == "x"; }
  boolean valueof_konst(String p, Object o, int i) { String c = p; return String.valueOf(i) == K; }
  boolean valueof_sparam(String p, Object o, int i) { String c = p; return String.valueOf(i) == p; }
  boolean valueof_oparam(String p, Object o, int i) { String c = p; return String.valueOf(i) == o; }
  boolean valueof_sfield(String p, Object o, int i) { String c = p; return String.valueOf(i) == f; }
  boolean valueof_ofield(String p, Object o, int i) { String c = p; return String.valueOf(i) == of; }
  boolean valueof_call(String p, Object o, int i) { String c = p; return String.valueOf(i) == g(); }
  boolean valueof_trim(String p, Object o, int i) { String c = p; return String.valueOf(i) == p.trim(); }
  boolean valueof_newstr(String p, Object o, int i) { String c = p; return String.valueOf(i) == new String("y"); }
  boolean valueof_intern(String p, Object o, int i) { String c = p; return String.valueOf(i) == p.intern(); }
  boolean valueof_concat(String p, Object o, int i) { String c = p; return String.valueOf(i) == (p + "z"); }
  boolean valueof_valueof(String p, Object o, int i) { String c = p; return String.valueOf(i) == String.valueOf(i); }
  boolean valueof_tostr(String p, Object o, int i) { String c = p; return String.valueOf(i) == o.toString(); }
  boolean valueof_ocall(String p, Object o, int i) { String c = p; return String.valueOf(i) == h(); }
  boolean valueof_copy(String p, Object o, int i) { String c = p; return String.valueOf(i) == c; }
  boolean valueof_ocast(String p, Object o, int i) { String c = p; return String.valueOf(i) == ((Object) p); }
  boolean valueof_nul(String p, Object o, int i) { String c = p; return String.valueOf(i) == null; }
  boolean valueof_sstatic(String p, Object o, int i) { String c = p; return String.valueOf(i) == sf; }
  boolean valueof_cast(String p, Object o, int i) { String c = p; return String.valueOf(i) == ((String) o); }
  boolean tostr_lit(String p, Object o, int i) { String c = p; return o.toString() == "x"; }
  boolean tostr_konst(String p, Object o, int i) { String c = p; return o.toString() == K; }
  boolean tostr_sparam(String p, Object o, int i) { String c = p; return o.toString() == p; }
  boolean tostr_oparam(String p, Object o, int i) { String c = p; return o.toString() == o; }
  boolean tostr_sfield(String p, Object o, int i) { String c = p; return o.toString() == f; }
  boolean tostr_ofield(String p, Object o, int i) { String c = p; return o.toString() == of; }
  boolean tostr_call(String p, Object o, int i) { String c = p; return o.toString() == g(); }
  boolean tostr_trim(String p, Object o, int i) { String c = p; return o.toString() == p.trim(); }
  boolean tostr_newstr(String p, Object o, int i) { String c = p; return o.toString() == new String("y"); }
  boolean tostr_intern(String p, Object o, int i) { String c = p; return o.toString() == p.intern(); }
  boolean tostr_concat(String p, Object o, int i) { String c = p; return o.toString() == (p + "z"); }
  boolean tostr_valueof(String p, Object o, int i) { String c = p; return o.toString() == String.valueOf(i); }
  boolean tostr_tostr(String p, Object o, int i) { String c = p; return o.toString() == o.toString(); }
  boolean tostr_ocall(String p, Object o, int i) { String c = p; return o.toString() == h(); }
  boolean tostr_copy(String p, Object o, int i) { String c = p; return o.toString() == c; }
  boolean tostr_ocast(String p, Object o, int i) { String c = p; return o.toString() == ((Object) p); }
  boolean tostr_nul(String p, Object o, int i) { String c = p; return o.toString() == null; }
  boolean tostr_sstatic(String p, Object o, int i) { String c = p; return o.toString() == sf; }
  boolean tostr_cast(String p, Object o, int i) { String c = p; return o.toString() == ((String) o); }
  boolean ocall_lit(String p, Object o, int i) { String c = p; return h() == "x"; }
  boolean ocall_konst(String p, Object o, int i) { String c = p; return h() == K; }
  boolean ocall_sparam(String p, Object o, int i) { String c = p; return h() == p; }
  boolean ocall_oparam(String p, Object o, int i) { String c = p; return h() == o; }
  boolean ocall_sfield(String p, Object o, int i) { String c = p; return h() == f; }
  boolean ocall_ofield(String p, Object o, int i) { String c = p; return h() == of; }
  boolean ocall_call(String p, Object o, int i) { String c = p; return h() == g(); }
  boolean ocall_trim(String p, Object o, int i) { String c = p; return h() == p.trim(); }
  boolean ocall_newstr(String p, Object o, int i) { String c = p; return h() == new String("y"); }
  boolean ocall_intern(String p, Object o, int i) { String c = p; return h() == p.intern(); }
  boolean ocall_concat(String p, Object o, int i) { String c = p; return h() == (p + "z"); }
  boolean ocall_valueof(String p, Object o, int i) { String c = p; return h() == String.valueOf(i); }
  boolean ocall_tostr(String p, Object o, int i) { String c = p; return h() == o.toString(); }
  boolean ocall_ocall(String p, Object o, int i) { String c = p; return h() == h(); }
  boolean ocall_copy(String p, Object o, int i) { String c = p; return h() == c; }
  boolean ocall_ocast(String p, Object o, int i) { String c = p; return h() == ((Object) p); }
  boolean ocall_nul(String p, Object o, int i) { String c = p; return h() == null; }
  boolean ocall_sstatic(String p, Object o, int i) { String c = p; return h() == sf; }
  boolean ocall_cast(String p, Object o, int i) { String c = p; return h() == ((String) o); }
  boolean copy_lit(String p, Object o, int i) { String c = p; return c == "x"; }
  boolean copy_konst(String p, Object o, int i) { String c = p; return c == K; }
  boolean copy_sparam(String p, Object o, int i) { String c = p; return c == p; }
  boolean copy_oparam(String p, Object o, int i) { String c = p; return c == o; }
  boolean copy_sfield(String p, Object o, int i) { String c = p; return c == f; }
  boolean copy_ofield(String p, Object o, int i) { String c = p; return c == of; }
  boolean copy_call(String p, Object o, int i) { String c = p; return c == g(); }
  boolean copy_trim(String p, Object o, int i) { String c = p; return c == p.trim(); }
  boolean copy_newstr(String p, Object o, int i) { String c = p; return c == new String("y"); }
  boolean copy_intern(String p, Object o, int i) { String c = p; return c == p.intern(); }
  boolean copy_concat(String p, Object o, int i) { String c = p; return c == (p + "z"); }
  boolean copy_valueof(String p, Object o, int i) { String c = p; return c == String.valueOf(i); }
  boolean copy_tostr(String p, Object o, int i) { String c = p; return c == o.toString(); }
  boolean copy_ocall(String p, Object o, int i) { String c = p; return c == h(); }
  boolean copy_copy(String p, Object o, int i) { String c = p; return c == c; }
  boolean copy_ocast(String p, Object o, int i) { String c = p; return c == ((Object) p); }
  boolean copy_nul(String p, Object o, int i) { String c = p; return c == null; }
  boolean copy_sstatic(String p, Object o, int i) { String c = p; return c == sf; }
  boolean copy_cast(String p, Object o, int i) { String c = p; return c == ((String) o); }
  boolean ocast_lit(String p, Object o, int i) { String c = p; return ((Object) p) == "x"; }
  boolean ocast_konst(String p, Object o, int i) { String c = p; return ((Object) p) == K; }
  boolean ocast_sparam(String p, Object o, int i) { String c = p; return ((Object) p) == p; }
  boolean ocast_oparam(String p, Object o, int i) { String c = p; return ((Object) p) == o; }
  boolean ocast_sfield(String p, Object o, int i) { String c = p; return ((Object) p) == f; }
  boolean ocast_ofield(String p, Object o, int i) { String c = p; return ((Object) p) == of; }
  boolean ocast_call(String p, Object o, int i) { String c = p; return ((Object) p) == g(); }
  boolean ocast_trim(String p, Object o, int i) { String c = p; return ((Object) p) == p.trim(); }
  boolean ocast_newstr(String p, Object o, int i) { String c = p; return ((Object) p) == new String("y"); }
  boolean ocast_intern(String p, Object o, int i) { String c = p; return ((Object) p) == p.intern(); }
  boolean ocast_concat(String p, Object o, int i) { String c = p; return ((Object) p) == (p + "z"); }
  boolean ocast_valueof(String p, Object o, int i) { String c = p; return ((Object) p) == String.valueOf(i); }
  boolean ocast_tostr(String p, Object o, int i) { String c = p; return ((Object) p) == o.toString(); }
  boolean ocast_ocall(String p, Object o, int i) { String c = p; return ((Object) p) == h(); }
  boolean ocast_copy(String p, Object o, int i) { String c = p; return ((Object) p) == c; }
  boolean ocast_ocast(String p, Object o, int i) { String c = p; return ((Object) p) == ((Object) p); }
  boolean ocast_nul(String p, Object o, int i) { String c = p; return ((Object) p) == null; }
  boolean ocast_sstatic(String p, Object o, int i) { String c = p; return ((Object) p) == sf; }
  boolean ocast_cast(String p, Object o, int i) { String c = p; return ((Object) p) == ((String) o); }
  boolean nul_lit(String p, Object o, int i) { String c = p; return null == "x"; }
  boolean nul_konst(String p, Object o, int i) { String c = p; return null == K; }
  boolean nul_sparam(String p, Object o, int i) { String c = p; return null == p; }
  boolean nul_oparam(String p, Object o, int i) { String c = p; return null == o; }
  boolean nul_sfield(String p, Object o, int i) { String c = p; return null == f; }
  boolean nul_ofield(String p, Object o, int i) { String c = p; return null == of; }
  boolean nul_call(String p, Object o, int i) { String c = p; return null == g(); }
  boolean nul_trim(String p, Object o, int i) { String c = p; return null == p.trim(); }
  boolean nul_newstr(String p, Object o, int i) { String c = p; return null == new String("y"); }
  boolean nul_intern(String p, Object o, int i) { String c = p; return null == p.intern(); }
  boolean nul_concat(String p, Object o, int i) { String c = p; return null == (p + "z"); }
  boolean nul_valueof(String p, Object o, int i) { String c = p; return null == String.valueOf(i); }
  boolean nul_tostr(String p, Object o, int i) { String c = p; return null == o.toString(); }
  boolean nul_ocall(String p, Object o, int i) { String c = p; return null == h(); }
  boolean nul_copy(String p, Object o, int i) { String c = p; return null == c; }
  boolean nul_ocast(String p, Object o, int i) { String c = p; return null == ((Object) p); }
  boolean nul_sstatic(String p, Object o, int i) { String c = p; return null == sf; }
  boolean nul_cast(String p, Object o, int i) { String c = p; return null == ((String) o); }
  boolean sstatic_lit(String p, Object o, int i) { String c = p; return sf == "x"; }
  boolean sstatic_konst(String p, Object o, int i) { String c = p; return sf == K; }
  boolean sstatic_sparam(String p, Object o, int i) { String c = p; return sf == p; }
  boolean sstatic_oparam(String p, Object o, int i) { String c = p; return sf == o; }
  boolean sstatic_sfield(String p, Object o, int i) { String c = p; return sf == f; }
  boolean sstatic_ofield(String p, Object o, int i) { String c = p; return sf == of; }
  boolean sstatic_call(String p, Object o, int i) { String c = p; return sf == g(); }
  boolean sstatic_trim(String p, Object o, int i) { String c = p; return sf == p.trim(); }
  boolean sstatic_newstr(String p, Object o, int i) { String c = p; return sf == new String("y"); }
  boolean sstatic_intern(String p, Object o, int i) { String c = p; return sf == p.intern(); }
  boolean sstatic_concat(String p, Object o, int i) { String c = p; return sf == (p + "z"); }
  boolean sstatic_valueof(String p, Object o, int i) { String c = p; return sf == String.valueOf(i); }
  boolean sstatic_tostr(String p, Object o, int i) { String c = p; return sf == o.toString(); }
  boolean sstatic_ocall(String p, Object o, int i) { String c = p; return sf == h(); }
  boolean sstatic_copy(String p, Object o, int i) { String c = p; return sf == c; }
  boolean sstatic_ocast(String p, Object o, int i) { String c = p; return sf == ((Object) p); }
  boolean sstatic_nul(String p, Object o, int i) { String c = p; return sf == null; }
  boolean sstatic_sstatic(String p, Object o, int i) { String c = p; return sf == sf; }
  boolean sstatic_cast(String p, Object o, int i) { String c = p; return sf == ((String) o); }
  boolean cast_lit(String p, Object o, int i) { String c = p; return ((String) o) == "x"; }
  boolean cast_konst(String p, Object o, int i) { String c = p; return ((String) o) == K; }
  boolean cast_sparam(String p, Object o, int i) { String c = p; return ((String) o) == p; }
  boolean cast_oparam(String p, Object o, int i) { String c = p; return ((String) o) == o; }
  boolean cast_sfield(String p, Object o, int i) { String c = p; return ((String) o) == f; }
  boolean cast_ofield(String p, Object o, int i) { String c = p; return ((String) o) == of; }
  boolean cast_call(String p, Object o, int i) { String c = p; return ((String) o) == g(); }
  boolean cast_trim(String p, Object o, int i) { String c = p; return ((String) o) == p.trim(); }
  boolean cast_newstr(String p, Object o, int i) { String c = p; return ((String) o) == new String("y"); }
  boolean cast_intern(String p, Object o, int i) { String c = p; return ((String) o) == p.intern(); }
  boolean cast_concat(String p, Object o, int i) { String c = p; return ((String) o) == (p + "z"); }
  boolean cast_valueof(String p, Object o, int i) { String c = p; return ((String) o) == String.valueOf(i); }
  boolean cast_tostr(String p, Object o, int i) { String c = p; return ((String) o) == o.toString(); }
  boolean cast_ocall(String p, Object o, int i) { String c = p; return ((String) o) == h(); }
  boolean cast_copy(String p, Object o, int i) { String c = p; return ((String) o) == c; }
  boolean cast_ocast(String p, Object o, int i) { String c = p; return ((String) o) == ((Object) p); }
  boolean cast_nul(String p, Object o, int i) { String c = p; return ((String) o) == null; }
  boolean cast_sstatic(String p, Object o, int i) { String c = p; return ((String) o) == sf; }
  boolean cast_cast(String p, Object o, int i) { String c = p; return ((String) o) == ((String) o); }
}
