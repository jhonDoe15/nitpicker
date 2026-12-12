package r;
import scala.util.Random$;
public class T {
    long r1() { return Random$.MODULE$.nextLong(); }
    boolean r2() { return Random$.MODULE$.nextBoolean(); }
    char r3() { return Random$.MODULE$.nextPrintableChar(); }
    void r4() { Random$.MODULE$.setSeed(1L); }
    Object r5() { return Random$.MODULE$.self(); }
    Object r6() { return Random$.MODULE$.javaRandomToRandom(null); }
    int r7() { int a = Random$.MODULE$.nextInt(); int b = Random$.MODULE$.nextInt(); return a + b; }
    int r8() { return Random$.MODULE$.nextInt() + Random$.MODULE$.nextInt(3); }
    int r9() { java.util.function.IntSupplier s = () -> Random$.MODULE$.nextInt(); return s.getAsInt(); }
    Object r10() { return new scala.util.Random() {}; }
    static class Sub extends scala.util.Random { }
    int r11() { return new Sub().nextInt(); }
    int r12() { return new scala.util.Random().nextInt() + new scala.util.Random(1).nextInt(); }
}
