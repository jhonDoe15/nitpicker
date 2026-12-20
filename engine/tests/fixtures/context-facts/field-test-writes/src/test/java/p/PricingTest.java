package p;

import java.time.Clock;
import org.springframework.test.util.ReflectionTestUtils;

class PricingTest {
    void fixesTheClock() {
        Pricing pricing = new Pricing();
        ReflectionTestUtils.setField(pricing, "clock", Clock.systemUTC());
        ReflectionTestUtils.setField(pricing, null, "cap", 2);
    }
}
