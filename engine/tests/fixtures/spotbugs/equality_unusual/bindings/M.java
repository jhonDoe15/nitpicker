package bindings;
class B { int a; public boolean equals(Object o) { return o instanceof B && ((B) o).a == a; } }
class And extends B {
 public boolean equals(Object o) {
  return o instanceof And s &&
 s.a == a &&
 a == 1;
 }
}
class Par extends B {
 public boolean equals(Object o) {
  return (
 o instanceof Par s
 && s.a == 1
 );
 }
}
class Or extends B {
 public boolean equals(Object o) {
  return a == 1
 || o instanceof Or s
 && s.a == 2;
 }
}
class Late extends B {
 public boolean equals(Object o) {
  return a == 1
 && o instanceof Late s
 && s.a == 2;
 }
}
class Not extends B {
 public boolean equals(Object o) {
  return !(o instanceof Not s
 && s.a == 2
 );
 }
}
class Tern extends B {
 public boolean equals(Object o) {
  return o instanceof Tern s
 ? s.a == 1
 : false;
 }
}
class If extends B {
 public boolean equals(Object o) {
  if (o instanceof If s
 && s.a == 1
 && a == 1) {
 return true; }
 return false;
 }
}
class Local extends B {
 public boolean equals(Object o) {
  boolean b = o instanceof Local s
 && s.a == 1
 && a == 1;
 return b;
 }
}
class Bare extends B {
 public boolean equals(Object o) {
  return
 o instanceof Bare s;
 }
}
class Eq extends B {
 public boolean equals(Object o) {
  return true
 == o instanceof Eq s;
 }
}
class Cast extends B {
 public boolean equals(Object o) {
  return (boolean) (o instanceof Cast s
 && s.a == 1);
 }
}
class Plain extends B {
 public boolean equals(Object o) {
  return o instanceof Plain
 && ((Plain) o).a == 2
 && a == 1;
 }
}
