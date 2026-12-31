package s;
import java.util.*;
enum N1 { A; public boolean equals(N1 o){ return true; } }
class N2 { public boolean equals(N2 o){ return true; } }
class N3b { public boolean equals(Object o){ return this==o; } public int hashCode(){return 1;} }
class N3 extends N3b { public boolean equals(N3 o){ return true; } }
abstract class N4 { public abstract boolean equals(N4 o); }
abstract class N5 { public boolean equals(N5 o){ return true; } }
class N6 { public boolean equals(String o){ return true; } }
class N7 extends N3b { public boolean equals(String o){ return true; } }
class N8 { public boolean equals(N8 o){ return true; } public boolean equals(Object o){ return true; } public int hashCode(){return 1;} }
class N9 { private boolean equals(N9 o){ return true; } }
class N10 { boolean equals(N10 o){ return true; } }
class N11 { public static boolean equals(N11 o){ return true; } }
class N12 { public int equals(N12 o){ return 1; } }
class N13 { public boolean equals(N13 o, int x){ return true; } }
class N14 { public boolean equals(int o){ return true; } }
class N15 { public boolean equals(List<String> o){ return true; } }
class N16 { public int compareTo(N16 o){ return 1; } }
class N17 implements Comparable<N17> { public int compareTo(N17 o){ return 1; } }
abstract class N18 { public abstract int compareTo(N18 o); }
abstract class N19 { public int compareTo(N19 o){ return 1; } }
class N20 implements Comparable { public int compareTo(N20 o){ return 1; } public int compareTo(Object o){ return 1; } }
class N21 { public int hashCode(){ return 1; } }
class N22 extends N3b { public int hashCode(){ return 2; } }
abstract class N23 { public int hashCode(){ return 1; } }
class N24 { public abstract static class Z { public abstract int hashCode(); } }
class N25 { int a; public int hashCode(){ return a; } }
class N26 { public final int hashCode(){ return super.hashCode(); } }
class N27 extends AbstractList<String> { public int hashCode(){ return 1; } public String get(int i){return "";} public int size(){return 0;} }
public class H { }
class N28 extends N28b { public boolean equals(N28 o){ return true; } }
class N28b { public boolean equals(N28b o){ return true; } }
class N29 { public boolean equals(N2 o){ return true; } }
interface N30 { boolean equals(N30 o); int compareTo(N30 o); }
class N31<T> { public boolean equals(N31<T> o){ return true; } }
class N32 { public boolean equals(N32 o){ return true; } public int hashCode(){ return 1; } }
class N33 { public boolean equals(N2 o){ return true; } public int hashCode(){ return 1; } }
record N34(int a) { public boolean equals(N34 o){ return true; } }
record N35(int a) { public int hashCode(){ return 1; } }
enum N36 { A; public boolean equals(String o){ return true; } }
class N37 { public boolean equals(N37 o){ return true; } public boolean equals(String o){ return true; } }
class N38 { public boolean equals(Object[] o){ return true; } }
class N39 { protected boolean equals(N39 o){ return true; } }
class N40 { protected int compareTo(N40 o){ return 1; } }
class N41 { int compareTo(N41 o){ return 1; } }
class N42 { public boolean compareTo(N42 o){ return true; } }
class N43 extends N17 { public int compareTo(N43 o){ return 1; } }
