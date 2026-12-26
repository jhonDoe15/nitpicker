package p;

import org.junit.jupiter.api.Test;
import org.springframework.boot.test.context.SpringBootTest;

@SpringBootTest
class AppTest {
    @Test
    void contextLoads() {
    }
}

@SpringBootTest
class PriceTest {
    @Test
    void rounds() {
        int cents = Math.round(1.25f * 100);
        assert cents == 125;
    }
}
