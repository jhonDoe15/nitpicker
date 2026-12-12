package annotated;

import javax.ws.rs.GET;
import org.springframework.context.annotation.Bean;

public class AppTest {
    @Bean
    public Foo testFoo(Dep d) {
        return new Foo(d);
    }

    @GET
    public String test() {
        return "x";
    }

    @MyClusterTest
    public void testThing(ClusterInstance c) {
    }

    public void testWithInstance(ClusterInstance c) {
    }

    @Override
    public void testOverridden() {
    }

    @Deprecated
    public void testOld() {
    }

    public void testPlain() {
    }
}
