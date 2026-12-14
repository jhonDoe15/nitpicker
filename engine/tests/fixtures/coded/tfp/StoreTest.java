package tfp;

import org.junit.Assert;
import org.junit.Test;

public class StoreTest {
    private boolean ready;

    @Test
    public void a() {
        init();
        Assert.assertTrue(ready);
    }

    @Test
    public void b() {
        this.reset();
        Assert.assertTrue(ready);
    }

    public void init() {
        ready = true;
    }

    public void reset() {
        ready = false;
    }

    public void forgotten() {
        Assert.assertTrue(ready);
    }
}
