package shop;

import static org.springframework.test.util.ReflectionTestUtils.setField;

class OwnHelperTest {
    void reads(Pricing pricing) {
        setField(pricing, "rate", 2);
        getField(pricing, "rate");
    }

    private void getField(Pricing pricing, String name) {}
}
