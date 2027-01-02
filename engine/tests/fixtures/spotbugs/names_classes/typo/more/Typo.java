package typo.more;
class A {
    private int hashcode() {
        return 1;
    }
    private boolean equal(Object o) {
        return true;
    }
    int z() {
        return hashcode() + (equal("") ? 1 : 0);
    }
    static String tostring() {
        return "";
    }
}
class B {
    String tostring() {
        return "";
    }
    Object z() {
        return new Object() {
            public int hashcode() {
                return 1;
            }
        };
    }
}
class C {
    long hashcode() {
        return 1;
    }
    Boolean equal(Object o) {
        return true;
    }
}
class D {
    @Deprecated int hashcode() {
        return 1;
    }
}
interface E {
    default int hashcode() {
        return 1;
    }
}
enum F {
    P;
    int hashcode() {
        return 1;
    }
}
record G(int hashcode, String tostring) {
}
@Deprecated class H {
    int hashcode() {
        return 1;
    }
}
record I(int a) {
    public int hashcode() {
        return a;
    }
}
