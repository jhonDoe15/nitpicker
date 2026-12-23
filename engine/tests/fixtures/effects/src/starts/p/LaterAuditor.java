package p;

import org.springframework.scheduling.annotation.Async;

public class LaterAuditor implements Auditor {
    @Async
    @Override
    public void audit(String text) {
        System.out.println(text);
    }
}
