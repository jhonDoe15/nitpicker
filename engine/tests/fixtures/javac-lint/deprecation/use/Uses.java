package use;

import lib.*;
import static lib.Base.helper;

public class Uses extends Middle implements Solid {
    public Uses() {
        super();
    }
    public Uses(int x) {
        System.out.println(x);
    }
    @Override
    public void spin() {}
    @Override
    public void turn() {}
    @Override
    public void fill() {}
    @Override
    public void erase() {}
    @Override
    public void roll() {}
    @Override
    protected void finalize() throws Throwable { super.finalize(); }
    void use(Box<String> box, Color color, Box<String>.Inner inner) throws OldError {
        String s = box.get();
        box.map(String::length);
        box.put(null);
        new Box<>("x");
        new Box<String>("y");
        new Box<>();
        inner.poke();
        Box<String>.OldInner oi = null;
        Color c = Color.GREEN;
        c = Color.BLUE;
        switch (color) {
            case GREEN: break;
            case BLUE: break;
            default: break;
        }
        switch (color) {
            case RED -> {}
            case GREEN -> {}
            default -> {}
        }
        helper();
        Base.helper();
        this.spin();
        super.spin();
        late();
        notDeprecated();
        inline();
        Object o = OldError.class;
        try { } catch (OldError e) { }
        java.util.List<OldError> list = null;
        new OldCtor();
        int size = OldCtor.SIZE;
        @Deprecated int local = 1;
        Shape shape = () -> {};
        shape.draw();
        new Shape() { public void draw() {} };
        new Shape() { @Override public void draw() {} @Override public void fill() {} };
    }
    @Mark
    void marked() {}
    void param(@Deprecated int p) {}
}

@SuppressWarnings("unused")
class Second extends Base {
    Second() {}
}

class Third extends Box<String> {
    Third() { super("x"); }
    Third(int i) { this(1L); }
    Third(long l) { }
}

class Shaped implements Shape {
    public void draw() {}
}

record Rec(OldError e) {}

class Fourth extends Base {
    /** @deprecated now */
    public void spin() {}
    @Deprecated
    public void turn() {}
}

class Fifth extends OldCtor {
    Fifth() { System.out.println(); }
    Fifth(int i) {
        super();
    }
}

@SuppressWarnings("x")
class Sixth
    extends OldCtor {
}

class Seventh extends Base implements Shape {}

class Eighth implements Solid {
    public void fill() {}
    public void draw() {}
}

interface Sub extends Shape {
    default void fill() {}
}

class Ninth {
    lib.OldError a;
    lib.
        OldError b;
    OldError[] arr = new OldError[2];
    <T extends OldError> void g(Object o) {
        if (o instanceof OldError) {}
        Object x = (OldError) o;
        Middle.helper();
        Base.<String>helper();
        new Middle().spin();
    }
}

class Tenth extends Base {
    void h() { int c = this.hashCode(); turn(); }
}
class Eleventh {
    void k() { int f = Doc.FIELD; new Doc(); Doc.E e = Doc.E.A; }
}
