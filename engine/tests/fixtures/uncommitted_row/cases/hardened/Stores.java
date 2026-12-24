package shop;

import java.util.Optional;
import org.springframework.data.jpa.repository.Query;
import org.springframework.data.repository.CrudRepository;
import org.springframework.transaction.annotation.Propagation;
import org.springframework.transaction.annotation.Transactional;

interface Parcels extends CrudRepository<Parcel, Long> {}

interface Tickets extends CrudRepository<Ticket, String> {}

interface Invoices extends CrudRepository<Invoice, Long> {}

interface QueriedOrders extends CrudRepository<Order, Long> {
    @Query("select o from Order o left join fetch o.lines where o.id = :id order by o.id")
    Optional<Order> withLines(Long id);

    @Query("select o from Order o where o.parent.id = :id")
    Optional<Order> findChildById(Long id);

    @Query("select o from Order o join o.customer c where c.id = :id")
    Optional<Order> findOfCustomerById(Long id);

    Optional<Order> findByIdIsNot(Long id);
}

interface CommittedOrders extends CrudRepository<Order, Long> {
    @Override
    @Transactional(propagation = Propagation.REQUIRES_NEW)
    <S extends Order> S save(S order);
}
