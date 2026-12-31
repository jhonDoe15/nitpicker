package s;
import java.util.*;
public class Z {
 public static class B { public boolean equals(Object o){ return this==o; } public int hashCode(){return 1;} }
 public enum N1 { A; public boolean equals(N1 o){ return true; } }
 public static class N2 { public boolean equals(N2 o){ return true; } }
 public static class N3 extends B { public boolean equals(N3 o){ return true; } }
 public static abstract class N4 { public abstract boolean equals(N4 o); }
 public static abstract class N5 { public boolean equals(N5 o){ return true; } }
 public static class N6 { public boolean equals(String o){ return true; } }
 public static class N7 extends B { public boolean equals(String o){ return true; } }
 public static class N10 { boolean equals(N10 o){ return true; } }
 public static class N14 { public boolean equals(int o){ return true; } }
 public static class N16 { public int compareTo(N16 o){ return 1; } }
 public static class N17 implements Comparable<N17> { public int compareTo(N17 o){ return 1; } }
 public static abstract class N18 { public abstract int compareTo(N18 o); }
 public static class N21 { public int hashCode(){ return 1; } }
 public static class N22 extends B { public int hashCode(){ return 2; } }
 public static abstract class N23 { public int hashCode(){ return 1; } }
 public static class N25 { int a; public int hashCode(){ return a; } }
 public static class N29 { public boolean equals(N2 o){ return true; } }
 public static class N32 { public boolean equals(N32 o){ return true; } public int hashCode(){ return 1; } }
 public static class N33 { public boolean equals(N2 o){ return true; } public int hashCode(){ return 1; } }
 public enum N36 { A; public boolean equals(String o){ return true; } }
 public static class N38 { public boolean equals(Object[] o){ return true; } }
 public static class N43 extends N17 { public int compareTo(N43 o){ return 1; } }
 public static class N44 extends B { public boolean equals(N44 o){ return true; } public int hashCode(){ return 4; } }
 public static class N45 extends B { public boolean equals(B o){ return true; } }
 public static class N46 extends N3 { public boolean equals(N46 o){ return true; } }
 public static class N47 extends B { boolean equals(N47 o){ return true; } }
 public static class N48 extends B { private boolean equals(N48 o){ return true; } }
 public static class N49 extends B { protected boolean equals(N49 o){ return true; } }
 public static class N50 extends B { public static boolean equals(N50 o){ return true; } }
 public static final class N51 extends B { public boolean equals(N51 o){ return true; } }
 public static abstract class N52 extends B { public boolean equals(N52 o){ return true; } }
 public static class N53 extends AbstractList<String> { public boolean equals(N53 o){ return true; } public String get(int i){return "";} public int size(){return 0;} }
 public static class N54<T> extends B { public boolean equals(N54<T> o){ return true; } }
 public static class N55 { static class In extends B { public boolean equals(In o){ return true; } } }
 public static class N56 extends N16 { public int compareTo(N56 o){ return 1; } }
 public static class N57 extends N17 { int compareTo(N57 o){ return 1; } }
 public static class N58 extends N17 { private int compareTo(N58 o){ return 1; } }
 public static class N59 extends N17 { public int compareTo(String o){ return 1; } }
 public static abstract class N60 extends N18b { public int compareTo(N60 o){ return 1; } }
 public static abstract class N18b implements Comparable<N18b> { }
 public static class N61 extends N18b { public int compareTo(N61 o){ return 1; } public int compareTo(N18b o){ return 1; } }
 public static class N62 extends N17 { public int compareTo(N62 o){ return 1; } public int compareTo(N17 o){ return 1; } }
 public static class N63 extends Date { public int compareTo(N63 o){ return 1; } }
 public static abstract class N64 extends N17 { public int compareTo(N64 o){ return 1; } }
 public static class N65 { public boolean equals(N65 o){ return true; } public int hashCode(){ return super.hashCode(); } }
 public static class N66 { public boolean equals(N66 o){ return true; } public final int hashCode(){ return 1; } }
 static class N67 { boolean equals(N67 o){ return true; } public int hashCode(){ return 1; } }
 static class N68 { private boolean equals(N68 o){ return true; } public int hashCode(){ return 1; } }
 static abstract class N69 { public boolean equals(N69 o){ return true; } public int hashCode(){ return 1; } }
 static class N70 { static boolean equals(N70 o){ return true; } public int hashCode(){ return 1; } }
 static class N71 { public boolean equals(N71 o){ return true; } public boolean equals(String o){ return true; } public int hashCode(){ return 1; } }
 static class N72 extends C0 { public boolean equals(N72 o){ return true; } }
 static class C0 { public int hashCode(){ return 1; } }
 static class N73 { public boolean equals(N73 o){ return true; } public abstract static class Q { } int x; public int hashCode(){ return x; } }
 static class N74 { int x; public boolean equals(N74 o){ return o.x==x; } public int hashCode(){ return x; } }
 record N75(int x) { public boolean equals(N75 o){ return o.x==x; } }
 static class N76 { Object o = new B(){ public boolean equals(B o){ return true; } }; }
 enum N77 { A { public boolean equals(N77 o){ return true; } } }
 enum N78 { A; boolean equals(N78 o){ return true; } }
 enum N79 { A; private boolean equals(N79 o){ return true; } }
 enum N80 { A; public static boolean equals(N80 o){ return true; } }
 enum N81 implements Q { A; public boolean equals(Q o){ return true; } }
 interface Q { }
 enum N82 { A; public int equals(N82 o){ return 1; } }
}
