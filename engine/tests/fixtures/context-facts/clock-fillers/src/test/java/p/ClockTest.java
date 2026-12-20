package p;

import static org.junit.jupiter.api.Assertions.assertEquals;

import java.time.Instant;
import java.time.LocalDate;

class ClockTest {
    void fillsAFixture(Service service, Repository repository) {
        Event event = new Event(1, Instant.now(), "payload");
        service.handle(event);
        assertEquals(1, repository.count());
    }

    void passesTheTimeOn(Service service) {
        service.handle(new Event(2, Instant.now(), "payload"));
    }

    void readsBackWhatItSet(Order order) {
        Instant now = Instant.now();
        order.setPlacedAt(now);
        assertEquals(now, order.getPlacedAt());
    }

    void comparesWithToday(Service service) {
        assertEquals(LocalDate.now(), service.today());
    }

    void comparesWhatTheSubjectDerived(Service service) {
        Instant now = Instant.now();
        service.handle(new Event(3, now, "payload"));
        assertEquals(now.plusSeconds(1), service.last());
    }

    void comparesAFixtureField(Service service) {
        Event event = new Event(4, Instant.now(), "payload");
        assertEquals(event.at(), service.last());
    }

    Instant stored;

    void storesInAField(Service service) {
        this.stored = Instant.now();
        service.handle(new Event(5, stored, "payload"));
    }

    record Event(int id, Instant at, String payload) {}

    interface Order {
        void setPlacedAt(Instant value);

        Instant getPlacedAt();
    }

    interface Service {
        void handle(Event event);

        LocalDate today();

        Instant last();
    }

    interface Repository {
        long count();
    }
}
