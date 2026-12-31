package s;
import java.util.*;
public class W {
 public static abstract class A1 { public boolean equals(A1 o){ return true; } public int hashCode(){ return 1; } }
 public static abstract class A2 { public boolean equals(A2 o){ return true; } }
 static abstract class A3 { public boolean equals(A3 o){ return true; } }
 static abstract class A4 { public boolean equals(A4 o){ return true; } public int hashCode(){ return 1; } }
 protected static class A5 { public boolean equals(A5 o){ return true; } }
 private static class A6 { public boolean equals(A6 o){ return true; } }
 public static class A7 { public boolean equals(A7 o){ return true; } public String toString(){ return ""; } }
 public static abstract class A8 { public boolean equals(A8 o){ return true; } public abstract int hashCode(); }
 public static class A9 extends Thread { public boolean equals(A9 o){ return true; } }
 public static class A10 extends OP { public boolean equals(A10 o){ return true; } }
 public static class OP { }
 public static class A11 { public Boolean equals(A11 o){ return true; } }
 public static class A12 { public synchronized boolean equals(A12 o){ return true; } }
 public static class A13 { public native boolean equals(A13 o); }
 public static class A14 { @Deprecated public boolean equals(A14 o){ return true; } }
 void loc(){ class L { public boolean equals(L o){ return true; } } new Object(){ public boolean equals(W o){ return true; } }; }
 // other
 public static class B { public boolean equals(Object o){ return this==o; } public int hashCode(){return 1;} }
 public static class BB extends B { }
 public static class B1 extends BB { public boolean equals(B o){ return true; } }
 public static class B2 extends BB { public boolean equals(BB o){ return true; } }
 public static class B3 extends OP { public boolean equals(OP o){ return true; } }
 public static class B4 implements Q { public boolean equals(Q o){ return true; } }
 public static class B5 extends B implements Q { public boolean equals(Q o){ return true; } }
 public interface Q { }
 public static class B6 extends B { boolean equals(B o){ return true; } }
 public static class B7 extends B { private boolean equals(B o){ return true; } }
 public static class B8 extends B { public static boolean equals(B o){ return true; } }
 public static class B9 extends B { public boolean equals(BB o){ return true; } }
 public static class B10 extends B { public boolean equals(B o){ return true; } public boolean equals(Object o){ return true; } }
 public static class B11 extends B { public boolean equals(B o){ return true; } public boolean equals(B11 o){ return true; } }
 public static abstract class B12 extends B { public boolean equals(B o){ return true; } }
 static class B13 extends B { public boolean equals(B o){ return true; } }
 public static class B14 extends OP { public boolean equals(OP o){ return true; } public int hashCode(){ return 1; } }
 public static class B15 extends EO { public boolean equals(EO o){ return true; } }
 public static class EO { public boolean equals(EO o){ return true; } }
 public static class B16 extends ArrayList<String> { public boolean equals(List<String> o){ return true; } }
 public static class B17 extends ArrayList<String> { public boolean equals(ArrayList<String> o){ return true; } }
 public static class B18 extends EO { public boolean equals(B18 o){ return true; } }
 public static class B19 { public boolean equals(BB o){ return true; } }
 public static class B20 extends B { static class In extends B { public boolean equals(B20 o){ return true; } } }
 public static class B21 extends B { public boolean equals(BB o){ return true; } public boolean equals(B o){ return true; } }
 public static class B22<T extends B> extends B { public boolean equals(T o){ return true; } }
 public static class B23<T> extends B { public boolean equals(T o, T p){ return true; } }
 enum E1 { A; public boolean equals(Enum<?> o){ return true; } }
 enum E2 { A { public boolean equals(E2 o){ return true; } }; public boolean equals(E2 o){ return false; } }
 // compareTo
 public static class C1 { public int compareTo(C1 o){ return 1; } }
 public static class C2 extends OP { public int compareTo(C2 o){ return 1; } }
 public static class C3 implements Comparable<String> { public int compareTo(C3 o){ return 1; } public int compareTo(String o){ return 1; } }
 public static abstract class C4 implements Comparable<String> { public int compareTo(C4 o){ return 1; } }
 public static abstract class C5 implements Comparable { public int compareTo(C5 o){ return 1; } }
 public static class C6 extends S { public int compareTo(C6 o){ return 1; } }
 public static class S { public int compareTo(String o){ return 1; } }
 public static class C7 extends S2 { public int compareTo(C7 o){ return 1; } }
 public static class S2 { public int compareTo(String o, int p){ return 1; } }
 public static class C8 extends S3 { public int compareTo(C8 o){ return 1; } }
 public static class S3 { public boolean compareTo(S3 o){ return true; } }
 public static class C9 extends S4 { public int compareTo(C9 o){ return 1; } }
 public static class S4 { private int compareTo(S4 o){ return 1; } }
 public static class C10 extends S5 { public int compareTo(C10 o){ return 1; } }
 public static class S5 extends C1 { }
 public static class C11 extends C1 { public static int compareTo(C11 o){ return 1; } }
 public static class C12 extends C1 { public long compareTo(C12 o){ return 1; } }
 public static class C13 extends Date { public int compareTo(C13 o){ return 1; } }
 public static class C14 extends C1 { public int compareTo(Object o){ return 1; } public int compareTo(C14 o){ return 1; } }
 public static class C15 extends C1 { public int compareTo(C1 o){ return 1; } }
 enum E3 { A; public int compareTo(E4 o){ return 1; } } enum E4 { A }
 public static class C16 extends CP { public int compareTo(C16 o){ return 1; } }
 public static class CP extends CQ implements Comparable<CP> { public int compareTo(CP o){ return 1; } } public static class CQ { }
 public static class C17 implements CI { public int compareTo(C17 o){ return 1; } } public interface CI { int compareTo(C17 o); }
 public static abstract class C18 implements CI { public int compareTo(C18 o){ return 1; } }
 public static abstract class C19 extends C1 { public abstract int compareTo(C19 o); }
}
