package tfp;

import org.junit.Assert;
import org.junit.Test;

public class ParserTest {
    @Test
    public void parsesPlain() {
        runAndAssert("a", "A");
    }

    @Test
    public void parsesEmpty() {
        check("", "");
    }

    @Test
    public void positive() {
        assert compute() > 0;
    }

    @Test
    public void printsOnly() {
        System.out.println(parse("a"));
    }

    @Test
    public void printsThroughHelper() {
        show("a");
    }

    @Test
    public void viaOverload() {
        run();
    }

    private void run() {
    }

    private void run(int times) {
        Assert.assertTrue(times > 0);
    }

    private void check(String in, String out) {
        runAndAssert(in, out);
    }

    private void runAndAssert(String in, String out) {
        Assert.assertEquals(out, parse(in));
    }

    private void show(String in) {
        System.out.println(parse(in));
    }

    private static String parse(String in) {
        return in.toUpperCase();
    }

    private static int compute() {
        return 1;
    }
}
