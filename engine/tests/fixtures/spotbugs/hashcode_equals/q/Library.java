package q;

import java.util.*;

public class Library {
    public static class AL extends ArrayList<String> { int a; public boolean equals(Object o) { return o instanceof AL && ((AL) o).a == a; } }
    public static class Vec extends Vector<String> { int a; public boolean equals(Object o) { return o instanceof Vec && ((Vec) o).a == a; } }
    public static class Dt extends Date { int a; public boolean equals(Object o) { return o instanceof Dt && ((Dt) o).a == a; } }
    public static class HT extends Hashtable<String, String> { int a; public boolean equals(Object o) { return o instanceof HT && ((HT) o).a == a; } }
    public static class HM extends HashMap<String, String> { int a; public boolean equals(Object o) { return o instanceof HM && ((HM) o).a == a; } }
    public static class LL extends LinkedList<String> { int a; public boolean equals(Object o) { return o instanceof LL && ((LL) o).a == a; } }
    public static class TS extends TreeSet<String> { int a; public boolean equals(Object o) { return o instanceof TS && ((TS) o).a == a; } }
    public static class Entry extends AbstractMap.SimpleEntry<String, String> { int a; Entry() { super("a", "b"); } public boolean equals(Object o) { return o instanceof Entry && ((Entry) o).a == a; } }
    public static class Imm extends AbstractMap.SimpleImmutableEntry<String, String> { int a; Imm() { super("a", "b"); } public boolean equals(Object o) { return o instanceof Imm && ((Imm) o).a == a; } }
    public static class Bits extends BitSet { int a; public boolean equals(Object o) { return o instanceof Bits && ((Bits) o).a == a; } }
    public static class Th extends Thread { int a; public boolean equals(Object o) { return o instanceof Th && ((Th) o).a == a; } }
    public static class PQ extends PriorityQueue<String> { int a; public boolean equals(Object o) { return o instanceof PQ && ((PQ) o).a == a; } }
    public static class Ex extends Exception { int a; public boolean equals(Object o) { return o instanceof Ex && ((Ex) o).a == a; } }
    public static class Lst extends AbstractList<String> {
        int a;

        public String get(int i) {
            return null;
        }

        public int size() {
            return a;
        }

        public boolean equals(Object o) {
            return o instanceof Lst && ((Lst) o).a == a;
        }
    }
}
