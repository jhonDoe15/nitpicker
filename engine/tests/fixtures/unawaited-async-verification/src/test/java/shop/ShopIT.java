package shop;

import static org.mockito.Mockito.never;
import static org.mockito.Mockito.timeout;
import static org.mockito.Mockito.verify;

import org.junit.jupiter.api.Test;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.test.context.bean.override.mockito.MockitoBean;

@SpringBootTest
class ShopIT {
    @MockitoBean
    private Mailer mailer;

    private Shop shop;

    @Test
    void reported() {
        shop.register("ann");
        verify(mailer).welcome("ann");
        verify(mailer, never()).receipt("bob");
        verify(mailer).reminder("ann");
    }

    @Test
    void calledBothWaysOrJoined() {
        shop.register("ann");
        verify(mailer).audit("ann");
        verify(mailer).invoice("ann");
    }

    @Test
    void waitsInTheVerify() {
        shop.register("ann");
        verify(mailer, timeout(1000)).welcome("ann");
    }

    @Test
    void waitsBefore() {
        shop.register("ann");
        Waiting.await();
        verify(mailer).welcome("ann");
    }

    @Test
    void waitsInAHelper() {
        shop.register("ann");
        settle();
        verify(mailer).welcome("ann");
    }

    private void settle() {
        Waiting.await();
    }
}
