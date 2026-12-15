package quiet;

import jakarta.persistence.EntityManager;
import java.util.List;
import org.springframework.scheduling.annotation.Scheduled;

/** A job over a list the code fixes still needs each item kept apart: one failing bin stops the rest. */
public class Sweeper {
    private static final List<String> BINS = List.of("drafts", "shelf");
    private final EntityManager em;

    public Sweeper(EntityManager em) {
        this.em = em;
    }

    @Scheduled(fixedDelay = 60000)
    public void scour() {
        for (String bin : BINS) {
            em.createNativeQuery("purge " + bin).executeUpdate();
        }
    }

    @Scheduled(fixedDelay = 60000)
    public void scourEach() {
        BINS.forEach(bin -> em.createNativeQuery("purge " + bin).executeUpdate());
    }
}
