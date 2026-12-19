package p;
import java.util.function.*;
public class A {
    { Supplier<String[]> s = () -> null; }
    final Supplier<String[]> anon = new Supplier<String[]>() { public String[] get() { return null; } };
    A() {}
    A(int x) {}
}
