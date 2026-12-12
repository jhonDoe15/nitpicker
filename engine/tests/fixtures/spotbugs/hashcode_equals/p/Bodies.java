package p;

public class Bodies {
    public static class C1 { int a; public boolean equals(Object o) { return o instanceof C1 && ((C1) o).a == a; } }
    public static class C2 { int a; public boolean equals(Object o) { return o == this; } }
    public static class C3 { int a; public boolean equals(Object o) { return this == o; } }
    public static class C4 { int a; public boolean equals(Object o) { return this != o; } }
    public static class C5 { int a; public boolean equals(Object o) { return (this == o); } }
    public static class C6 { int a; public boolean equals(Object o) { return !(o != this); } }
    public static class C7 { int a; public boolean equals(Object o) { return !!(this == o); } }
    public static class C8 { int a; public boolean equals(Object o) { return !(this == o); } }
    public static class C9 { int a; public boolean equals(Object o) { return o == this ? true : false; } }
    public static class C10 { int a; public boolean equals(Object o) { return o == this ? false : true; } }
    public static class C11 { int a; public boolean equals(Object o) { return o != this ? false : true; } }
    public static class C12 { int a; public boolean equals(Object o) { if (o == this) { return true; } return false; } }
    public static class C13 { int a; public boolean equals(Object o) { if (o == this) { return true; } else { return false; } } }
    public static class C14 { int a; public boolean equals(Object o) { if (this != o) { return false; } else { return true; } } }
    public static class C15 { int a; public boolean equals(Object o) { if (o != this) return false; return true; } }
    public static class C16 { int a; public boolean equals(Object o) { return (Object) this == o; } }
    public static class C17 { int a; public boolean equals(Object o) { return false; } }
    public static class C18 { int a; public boolean equals(Object o) { return (false); } }
    public static class C19 { int a; public boolean equals(Object o) { return !true; } }
    public static class C20 { int a; public boolean equals(Object o) { return 1 > 2; } }
    public static class C21 { int a; public boolean equals(Object o) { return true; } }
    public static class C22 { int a; public boolean equals(Object o) { return o instanceof C22; } }
    public static class C23 { int a; public boolean equals(Object o) { return ((o instanceof C23)); } }
    public static class C24 { int a; public boolean equals(Object o) { return o instanceof java.util.List<?>; } }
    public static class C25 { int a; public boolean equals(Object o) { return o instanceof int[]; } }
    public static class C26 { int a; public boolean equals(Object o) { return o instanceof C26 c && c.a == a; } }
    public static class C27 { int a; public boolean equals(Object o) { return o instanceof C27 c; } }
    public static class C28 { int a; public boolean equals(Object o) { return o == o; } }
    public static class C29 { int a; public boolean equals(Object o) { return this == this; } }
    public static class C30 { int a; public boolean equals(Object o) { return null == o; } }
    public static class C31 { int a; public boolean equals(Object o) { return o == this || o == null; } }
    public static class C32 { int a; public boolean equals(Object o) { return o != null && o == this; } }
    public static class C33 { int a; public boolean equals(Object o) { boolean same = this == o; return same; } }
    public static class C34 { int a; public boolean equals(Object o) { System.out.println("x"); return this == o; } }
    public static class C35 { int a; public boolean equals(Object o) { if (o == null) { return false; } return o == this; } }
    public static class C36 { int a; public boolean equals(Object o) { if (o == null) { return false; } return false; } }
    public static class C37 { int a; public boolean equals(Object o) { if (o == null) { return false; } else { return false; } } }
    public static class C38 { int a; public boolean equals(Object o) { return o != null ? false : false; } }
    public static class C39 { int a; public boolean equals(Object o) { return Boolean.FALSE; } }
    public static class C40 { int a; public boolean equals(Object o) { boolean r = false; return r; } }
    public static class C41 { int a; public boolean equals(Object o) { throw new UnsupportedOperationException(); } }
    public static class C42 { int a; public boolean equals(Object o) { return super.equals(o); } }
    public static class C43 { int a; public boolean equals(Object o) { return java.util.Objects.equals(o, this); } }
}
