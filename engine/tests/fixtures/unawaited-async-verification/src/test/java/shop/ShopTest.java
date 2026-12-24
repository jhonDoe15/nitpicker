package shop;

import static org.mockito.Mockito.verify;

import org.mockito.Mock;

class ShopTest {
    @Mock
    private Mailer mailer;

    void unit() {
        new Shop(mailer, Runnable::run).register("ann");
        verify(mailer).welcome("ann");
    }
}
