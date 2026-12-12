package p;

public class Straight {
    public static class C1 { int a; public boolean equals(Object o) { System.out.println(); return false; } }
    public static class C2 { int a; public boolean equals(Object o) { int x = 1; return false; } }
    public static class C3 { int a; public boolean equals(Object o) { a = 3; return false; } }
    public static class C4 { int a; public boolean equals(Object o) { Object x = o; x = null; return false; } }
    public static class C5 { int a; public boolean equals(Object o) { Runnable r = () -> { }; return false; } }
    public static class C6 { int a; public boolean equals(Object o) { Runnable r = () -> System.out.println(); return false; } }
    public static class C7 { int a; public boolean equals(Object o) { String s = o.toString(); return false; } }
    public static class C8 { int a; public boolean equals(Object o) { int[] arr = {a}; a = arr.length; return false; } }
    public static class C9 { int a; public boolean equals(Object o) { String s = "" + o; return false; } }
    public static class C10 { int a; public boolean equals(Object o) { long l = (long) a; return false; } }
    public static class C11 { int a; public boolean equals(Object o) { { int z = 2; } return false; } }
    public static class C12 { int a; public boolean equals(Object o) { Object x = new Object() { }; return false; } }
    public static class C13 { int a; public boolean equals(Object o) { for (;;) { break; } return false; } }
    public static class C14 { int a; public boolean equals(Object o) { label: { break label; } return false; } }
    public static class C15 { int a; public boolean equals(Object o) { a++; return false; } }
    public static class C16 { int a; public boolean equals(Object o) { class L { } return false; } }
    public static class C17 { int a; public boolean equals(Object o) { switch (a) { default: } return false; } }
    public static class C18 { int a; public boolean equals(Object o) { boolean c = o instanceof String; return false; } }
    public static class C19 { int a; public boolean equals(Object o) { Runnable r = () -> { boolean b = o instanceof Short; }; return false; } }
    public static class C20 { int a; public boolean equals(Object o) { if (o == null) { System.out.println(); } return false; } }
    public static class C21 { int a; public boolean equals(Object o) { try { return false; } finally { a = 2; } } }
    public static class C22 { int a; public boolean equals(Object o) { while (o == null) { o = this; } return false; } }
    public static class C23 { int a; public boolean equals(Object o) { boolean c = a == 1; return false; } }
    public static class C24 { int a; public boolean equals(Object o) { boolean c = !(o == null); return false; } }
    public static class C25 { int a; public boolean equals(Object o) { int y = a > 0 ? 1 : 2; return false; } }
    public static class C26 { int a; public boolean equals(Object o) { assert a > 0; return false; } }
    public static class C27 { int a; public boolean equals(Object o) { synchronized (this) { a = 1; } return false; } }
    public static class C28 { int a; public boolean equals(Object o) { boolean b = a == 1 && a == 2; return false; } }
    public static class C29 { int a; public boolean equals(Object o) { switch (a) { case 1: a = 2; break; default: } return false; } }
    public static class C30 { int a; public boolean equals(Object o) { var s = switch (a) { case 1 -> 2; default -> 3; }; return false; } }
    public static class C31 { int a; public boolean equals(Object o) { boolean c = o instanceof String s && s.isEmpty(); return false; } }
    public static class C32 { int a; public boolean equals(Object o) { for (int i = 0; i < 2; i++) { a = i; } return false; } }
    public static class C33 { int a; public boolean equals(Object o) { int x = 1; return this == o; } }
    public static class C34 { int a; public boolean equals(Object o) { Object x = o; return this == x; } }
    public static class C35 { int a; public boolean equals(Object o) { a = 1; return this == o; } }
    public static class C36 { int a; public boolean equals(Object o) { int x = 1; return o instanceof C36; } }
    public static class C37 { int a; public boolean equals(Object o) { Object x = o; return x instanceof C37; } }
    public static class C38 { int a; public boolean equals(Object o) { System.out.println(); return o instanceof C38; } }
}
