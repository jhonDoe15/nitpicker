package shop;

import java.util.List;

public interface EventRepository {
    List<Event> findPending();

    Event save(Event event);

    Event findById(long id);
}
