package shop; import java.util.List; public interface EventRepository { List<Event> findAll(); List<Event> findPending(); Event save(Event e); Event findById(long id);}
