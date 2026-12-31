package marked;
import java.lang.annotation.*;
@Retention(RetentionPolicy.RUNTIME) @interface R {
}
@Retention(RetentionPolicy.SOURCE) @interface S {
}
@interface C {
}
@Retention(RetentionPolicy.RUNTIME) @Target(ElementType.TYPE_USE) @interface U {
}
class A {
    @R String n1;
    Object r() {
        return n1;
    }
}
class B {
    @S String n2;
    @SuppressWarnings("x") String n3;
    Object r() {
        return n2 + n3;
    }
}
class D {
    @C String n4;
    Object r() {
        return n4;
    }
    @C String n5 = null;
    @R String n6 = null;
    Object q() {
        return n5 + n6;
    }
}
class E {
    @R String n7;
    @C String n8;
    int z() {
        return n7.length() + n8.length();
    }
    @Deprecated String n9;
    int zz() {
        return n9.length();
    }
}
class F {
    @U String m1;
    java.util.List<@U String> m2;
    Object r() {
        return m1 + m2;
    }
}
class G {
    @Deprecated String m3 = null;
    int r() {
        return m3.length();
    }
}
class H {
    String _a1;
    String _a2 = null;
    int r() {
        return _a1.length() + _a2.length();
    }
}
class I {
    String _a3;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return _a3 + x1 + x2 + x3 + x4;
    }
}
class J {
    static String a1;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return a1 + x1 + x2 + x3 + x4;
    }
}
class K {
    @Deprecated String a3 = null;
    String x1;
    String x2;
    String x3;
    String x4;
    Object r() {
        return a3 + x1 + x2 + x3 + x4;
    }
}
