package shop;

import static org.mockito.Mockito.never;
import static org.mockito.Mockito.timeout;
import static org.mockito.Mockito.verify;

import org.awaitility.Awaitility;
import org.springframework.boot.test.context.SpringBootTest;
import org.springframework.test.context.bean.override.mockito.MockitoBean;

@SpringBootTest
class ShopIT {
    @MockitoBean
    private Mailer mailer;

    private Shop shop;

    void reported() {
        shop.register("ann");
        verify(mailer).welcome("ann");
        verify(mailer, never()).receipt("bob");
        verify(mailer).reminder("ann");
    }

    void calledBothWaysOrJoined() {
        shop.register("ann");
        verify(mailer).audit("ann");
        verify(mailer).invoice("ann");
    }

    void waitsInTheVerify() {
        shop.register("ann");
        verify(mailer, timeout(1000)).welcome("ann");
    }

    void waitsBefore() {
        shop.register("ann");
        Awaitility.await();
        verify(mailer).welcome("ann");
    }

    void waitsInAHelper() {
        shop.register("ann");
        settle();
        verify(mailer).welcome("ann");
    }

    private void settle() {
        Awaitility.await();
    }
}
