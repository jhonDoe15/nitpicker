package shop;

import static org.springframework.test.util.ReflectionTestUtils.getField;

import org.springframework.test.util.ReflectionTestUtils;

class PricingTest {
    private static final String RATE = "rate";

    void reaches(Pricing pricing, String member, java.util.ArrayList<String> library) {
        ReflectionTestUtils.invokeMethod(pricing, "round", 1);
        ReflectionTestUtils.getField(pricing, RATE);
        getField(pricing, "region");
        ReflectionTestUtils.invokeMethod(pricing, "total", 1);
        ReflectionTestUtils.getField(pricing, "open");
        ReflectionTestUtils.setField(pricing, "rate", 2);
        ReflectionTestUtils.invokeMethod(pricing, member);
        ReflectionTestUtils.getField(library, "size");
    }
}
