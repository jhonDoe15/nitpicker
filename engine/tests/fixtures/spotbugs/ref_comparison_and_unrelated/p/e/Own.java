package p.e;
interface I1 {}
interface I2 {}
interface I3 extends I1 {}
class C1 {}
class C2 {}
final class F1 {}
class C3 implements I1 {}
class C4 extends C1 implements I2 {}
abstract class A1 {}
enum E1 { X }
record R1(int a) {}
