package supertypes;
interface I { }
interface J extends I { }
class B0 { int a; public boolean equals(Object o) { return o instanceof B0 && ((B0) o).a == a; } public int hashCode() { return a; } }
class P { int a; }
class C01 implements I { public boolean equals(Object o) { return o instanceof I; } } // iface
class C02 implements J { public boolean equals(Object o) { return o instanceof I; } } // iface-above
class C03 implements java.util.Map.Entry<String,String> { public String getKey() { return ""; } public String getValue() { return ""; } public String setValue(String s) { return ""; } public boolean equals(Object o) { return o instanceof java.util.Map.Entry && ((java.util.Map.Entry<?,?>) o).getKey() == ""; } } // entry
class C04 implements java.util.Map.Entry<String,String> { public String getKey() { return ""; } public String getValue() { return ""; } public String setValue(String s) { return ""; } public boolean equals(Object o) { return ((java.util.Map.Entry<?,?>) o).getKey() == ""; } } // entry-cast
class C05 extends P { public boolean equals(Object o) { return o instanceof P; } } // super-noequals
class C06 extends P { public boolean equals(Object o) { return ((P) o).a == a; } } // super-cast
class C07 extends C05 { public boolean equals(Object o) { return o instanceof P; } } // grand
class C08 { public boolean equals(Object o) { return o instanceof I; } } // unrelated-iface
class C09 { public boolean equals(Object o) { return o instanceof C10; } } // sub
class C10 extends C09 { public boolean equals(Object o) { return o instanceof Object; } } // object
class C11 { public boolean equals(Object o) { return o instanceof P && o.hashCode() == 3; } } // unrelated
class C12 extends P { public boolean equals(Object o) { return P.class.isInstance(o); } } // isinst-super
class C13 extends P { public boolean equals(Object o) { return o.getClass() == P.class; } } // const-super
class C14 { public boolean equals(Object o) { switch (o) { case C14 c: return true; default: return false; } } } // switch
class C15 { int a; public boolean equals(Object o) { return a == ((Number) o).intValue(); } } // cast-unrelated
class C16 implements I { public boolean equals(Object o) { return o == null ? false : ((I) o) == this; } } // cast-id
