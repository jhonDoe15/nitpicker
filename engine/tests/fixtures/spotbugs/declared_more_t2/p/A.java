package p;
import java.text.*;
import java.util.function.*;
public class A {
    final SimpleDateFormat f = new SimpleDateFormat("hh:mm");
    final Supplier<String[]> s = () -> null;
    final Supplier<SimpleDateFormat> d = () -> new SimpleDateFormat("KK:mm");
    final Runnable r = () -> { throw new RuntimeException(); };
    A() {}
    A(int x) {}
    A(long x) {}
}
