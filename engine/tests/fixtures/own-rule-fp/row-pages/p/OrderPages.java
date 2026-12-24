package p;

import java.util.List;
import org.springframework.data.domain.Page;
import org.springframework.data.domain.PageRequest;
import org.springframework.data.domain.Pageable;
import org.springframework.data.domain.Sort;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.Repository;

public interface OrderPages extends Repository<OrderPages.Order, String> {
    record Order(String id, String state) {}

    Page<Order> findByState(String state, Pageable paging);

    Page<Order> findByStateOrderById(String state, Pageable paging);

    @Query("select o from Order o where o.state = :state")
    Page<Order> inState(String state, Pageable paging);

    @Query("select o from Order o where o.state = :state order by o.id")
    Page<Order> sortedInState(String state, Pageable paging);

    void archive(List<Order> orders);

    default Page<Order> derived(int page) {
        return findByState("open", PageRequest.of(page, 50));
    }

    default Page<Order> queried(int page) {
        return inState("open", PageRequest.of(page, 50));
    }

    default Page<Order> held(int page) {
        Pageable paging = PageRequest.of(page, 50);
        return findByState("open", paging);
    }

    default Page<Order> secondPage() {
        return findByState("open", PageRequest.of(1, 50));
    }

    default Page<Order> sortedByName(int page) {
        return findByStateOrderById("open", PageRequest.of(page, 50));
    }

    default Page<Order> sortedByQuery(int page) {
        return sortedInState("open", PageRequest.of(page, 50));
    }

    default Page<Order> sortedByRequest(int page) {
        return findByState("open", PageRequest.of(page, 50, Sort.by("id")));
    }

    default Page<Order> passedOn(Pageable paging) {
        return findByState("open", paging);
    }

    default void nextBatch() {
        archive(findByState("done", PageRequest.of(0, 500)).getContent());
    }
}
