package p;
import java.util.*;
import java.io.Serializable;
interface I {}
interface J extends I {}
class B implements I {}
class C extends B implements I {}
class D extends B implements J {}
class E extends ArrayList<String> implements List<String> {}
class F extends ArrayList<String> implements Serializable, RandomAccess {}
class G extends B implements I, J {}
class H extends C {}
abstract class K extends AbstractList<String> implements List<String>, Collection<String> {}
class L extends Object implements Serializable {}
class M extends Exception implements Serializable {}
interface N extends I, J {}
class O implements I, J {}
class P2 extends B implements Comparable<P2>, I { public int compareTo(P2 o) { return 0; } }
enum Q implements Serializable { X }
class R extends HashMap<String, String> implements Map<String, String>, Cloneable {}
public class A {
  class Inner extends B implements I {}
  Object o = new B() { };
}
