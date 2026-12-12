package q;
import scala.util.Random;
import scala.util.Random$;
public class S {
    int r1() { return new Random().nextInt(); }
    int r2() { return new Random(42L).nextInt(); }
    int r3() { return Random$.MODULE$.nextInt(); }
    int r4() { return Random$.MODULE$.nextInt(5); }
    String r5() { return Random$.MODULE$.nextString(5); }
    Random r6() { return Random$.MODULE$; }
    int r7() { return Random.nextInt$static(); }
    Random r8() { return new Random(new java.util.Random()); }
    double r9() { return Random$.MODULE$.nextDouble(); }
    long r10(Random r) { return r.nextLong(); }
}
