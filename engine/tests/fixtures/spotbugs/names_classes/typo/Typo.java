package typo;
class A {
    public int hashcode() {
        return 1;
    }
    public String tostring() {
        return "";
    }
    public boolean equal(Object o) {
        return true;
    }
}
class B {
    int hashcode() {
        return 1;
    }
    private String tostring() {
        return "";
    }
    boolean equal(Object o) {
        return true;
    }
}
class C {
    public static int hashcode() {
        return 1;
    }
    public Object tostring() {
        return "";
    }
    public boolean equal(C o) {
        return true;
    }
}
class D {
    public int hashcode(int i) {
        return 1;
    }
    public String tostring(int i) {
        return "";
    }
    public int equal(Object o) {
        return 1;
    }
}
interface E {
    int hashcode();
    String tostring();
    boolean equal(Object o);
}
class F {
    protected int hashcode() {
        return 1;
    }
    protected String tostring() {
        return "";
    }
    protected boolean equal(Object o) {
        return true;
    }
    public int hashCode() {
        return 1;
    }
    public String toString() {
        return "";
    }
    public boolean equals(Object o) {
        return o == this;
    }
}
abstract class G {
    public abstract int hashcode();
    public abstract String tostring();
    public abstract boolean equal(Object o);
}
class H extends A {
    public int hashcode() {
        return 1;
    }
    public String tostring() {
        return "";
    }
    public boolean equal(Object o) {
        return true;
    }
}
