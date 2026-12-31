package names;
class V { static boolean isEqual(Object a) { return true; } static boolean sameEquals(Object a) { return true; } static boolean equal(Object a) { return true; } static boolean equalsX(Object a) { return true; } }
class D { Object x; int a; boolean up(Object o) { return a == 3; } }
class A1 extends D { public boolean equals(Object o) { return equalsFoo(o); } boolean equalsFoo(Object o) { return a > 1; } }
class A2 extends D { public boolean equals(Object o) { return equal(o); } boolean equal(Object o) { return a > 1; } }
class A3 extends D { public boolean equals(Object o) { return isEqual(o); } boolean isEqual(Object o) { return a > 1; } }
class A4 extends D { public boolean equals(Object o) { return V.isEqual(o); } }
class A5 extends D { public boolean equals(Object o) { return V.sameEquals(o); } }
class A6 extends D { public boolean equals(Object o) { return V.equal(o); } }
class A7 extends D { public boolean equals(Object o) { return V.equalsX(o); } }
class A8 extends D { A8 t; public boolean equals(Object o) { return t.up(o); } }
class A9 extends D { D t; public boolean equals(Object o) { return t.up(o); } }
class B1 extends D { public boolean equals(Object o) { return super.up(o); } }
class B2 extends D { B2 t; public boolean equals(Object o) { return t.my(o); } boolean my(Object o) { return a > 1; } }
class B4 extends D { public boolean equals(Object o) { return compareEquals(o); } private boolean compareEquals(Object o) { return a > 1; } }
class B5 extends D { public boolean equals(Object o) { return Equals(o); } private boolean Equals(Object o) { return a > 1; } }
class B6 extends D { public boolean equals(Object o) { return equalsP(o); } private boolean equalsP(Object o) { return a > 1; } }
class B7 extends D { public boolean equals(Object o) { return equalsP(o); } static boolean equalsP(Object o) { return o == null; } }
