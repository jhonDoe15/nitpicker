package p;

import java.io.File;
import java.io.InputStream;
import java.math.BigDecimal;
import java.util.Collection;
import java.util.Date;
import java.util.List;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.ConcurrentHashMap;
import java.util.concurrent.ConcurrentMap;
import java.util.concurrent.atomic.AtomicInteger;

/** The priority follows the type of the value; priority 3 is not reported. */
public class Priorities {
    static class Mutable { int count; }
    static class Holds { final List<String> items = new java.util.ArrayList<>(); }
    static class HoldsArray { final int[] numbers = new int[1]; }
    static class HoldsBuilder { final StringBuilder text = new StringBuilder(); }
    static class Plain { int size; String name; }
    static class OnlyStatic { static int counter; }
    static class Child extends Mutable { }
    static class Widened extends Plain { int extra; }
    static class Wrapper { final Mutable inner = new Mutable(); }
    interface Shape { }
    static abstract class Base { }
    enum Color { RED; int shade; }
    record Point(int x, int y) { }
    static class Subclass extends java.util.ArrayList<String> { }

    private final ConcurrentMap<String, Object> shared = new ConcurrentHashMap<>();

    void list(List<String> value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void collection(Collection<String> value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void map(Map<String, String> value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void array(byte[] value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void objects(Object[] value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void date(Date value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void atomic(AtomicInteger value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void thread(Thread value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void throwable(Throwable value) { shared.putIfAbsent("a", value); System.out.println(value); }

    void holdsList(Holds value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void holdsArray(HoldsArray value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void holdsBuilder(HoldsBuilder value) { shared.putIfAbsent("a", value); System.out.println(value); }

    void mutableClass(Mutable value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void widened(Widened value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void shape(Shape value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void base(Base value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void runnable(Runnable value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void number(Number value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void charSequence(CharSequence value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void builderBuffer(StringBuffer value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void file(File value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void stream(InputStream value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void decimal(BigDecimal value) { shared.putIfAbsent("a", value); System.out.println(value); }

    void objectIsQuiet(Object value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void stringIsQuiet(String value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void boxedIsQuiet(Integer value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void builderIsQuiet(StringBuilder value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void optionalIsQuiet(Optional<String> value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void plainIsQuiet(Plain value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void staticIsQuiet(OnlyStatic value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void childIsQuiet(Child value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void wrapperIsQuiet(Wrapper value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void subclassIsQuiet(Subclass value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void enumIsQuiet(Color value) { shared.putIfAbsent("a", value); System.out.println(value); }
    void recordIsQuiet(Point value) { shared.putIfAbsent("a", value); System.out.println(value); }
    <T> void typeVariableIsQuiet(T value) { shared.putIfAbsent("a", value); System.out.println(value); }

    void newTypeCounts() {
        Object value = new java.util.ArrayList<String>();
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    void newTypeMutable() {
        Object value = new Mutable();
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    void callResultTypeCounts() {
        Object value = make();
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    void lastValueWins() {
        Object value = new Object();
        value = new java.util.ArrayList<String>();
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    void lastValueIsPlainIsQuiet() {
        Object value = new java.util.ArrayList<String>();
        value = new Object();
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    void branchesMergeToDeclaredType(boolean flag) {
        Object value;
        if (flag) {
            value = new java.util.ArrayList<String>();
        } else {
            value = new Object();
        }
        shared.putIfAbsent("a", value);
        System.out.println(value);
    }

    List<String> make() { return null; }
}
