package shop;

import java.util.Iterator;
import java.util.Optional;
import java.util.concurrent.CompletableFuture;
import java.util.concurrent.Executor;
import java.util.concurrent.TimeUnit;
import org.springframework.context.annotation.Bean;
import org.springframework.scheduling.annotation.Async;
import org.springframework.transaction.annotation.Transactional;

@Transactional
public class SilentToo {
    private Orders orders;
    private Jobs jobs;
    private Parcels parcels;
    private Tickets tickets;
    private CommittedOrders committed;
    private Tasks tasks;
    private OtherTasks others;
    private PatientTasks patient;
    private RetriedTasks retried;
    private Declared declared;
    private QueryTasks queries;
    private Executor given;
    private CompletableFuture<Void> earlier;

    public void idFromAHelper(Long id) {
        Order order = new Order();
        write(id, order);
        tasks.byId(orders.save(order).getId());
    }

    private static void write(Long id, Order order) {
        order.setNote("changed");
        order.setId(id);
    }

    public void idFromAnOptional(Long id) {
        Order order = new Order();
        Optional.ofNullable(id).ifPresent(order::setId);
        tasks.byId(orders.save(order).getId());
    }

    public void idFromALambda(Long id) {
        Order order = new Order();
        Optional.ofNullable(id).ifPresent(known -> order.setId(known));
        tasks.byId(orders.save(order).getId());
    }

    public void idInTheField(String code) {
        others.ticket(tickets.save(Ticket.coded(code)).getCode());
    }

    public void idThroughALibrary(Long id) {
        Parcel parcel = new Parcel();
        parcel.setId(id);
        others.parcel(parcels.save(parcel).getId());
    }

    public void idFromAList(Iterator<String> known) {
        String id = known.next();
        jobs.save(new Job(id));
        tasks.job(id);
    }

    public void onlyWhenThere(Long id) {
        Order order = id == null ? new Order() : orders.findById(id).orElseThrow();
        orders.save(order);
        if (id != null) {
            tasks.byId(order.getId());
        }
    }

    public void beforeTheSaveOfARound(int count) {
        Order last = new Order();
        for (int at = 0; at < count; at++) {
            if (at > 0) {
                tasks.byId(last.getId());
            }
            last = orders.save(new Order());
        }
    }

    public void committedAlone() {
        tasks.byId(committed.save(new Order()).getId());
    }

    public void patientWork() throws InterruptedException {
        Order saved = orders.save(new Order());
        Long id = saved.getId();
        patient.template(id);
        patient.awaited(id);
        patient.helperPauses(id);
        patient.spins(id);
        patient.looksTwice(id);
        patient.startsOver(id, 3);
        patient.later(id);
        patient.keepsItsOwn(saved);
        patient.waitsForATurn(id);
        patient.waitsForAPermit(id);
        retried.onTheClass(id);
        declared.onTheInterface(id);
        queries.others(id);
    }

    public void afterOtherWork() {
        Order saved = orders.save(new Order());
        earlier.thenRunAsync(() -> tasks.inCaller(saved.getId()));
    }

    public void executorsThatWait() {
        Order saved = orders.save(new Order());
        others.held(saved.getId());
        given.execute(() -> tasks.inCaller(saved.getId()));
        CompletableFuture.runAsync(() -> tasks.inCaller(saved.getId()), new AfterCommitExecutor());
        Executor slow = CompletableFuture.delayedExecutor(5, TimeUnit.SECONDS);
        slow.execute(() -> tasks.inCaller(saved.getId()));
    }
}

class OtherTasks {
    private Orders orders;
    private Parcels parcels;
    private Tickets tickets;
    private Invoices invoices;

    @Bean
    Executor heldBack() {
        return new AfterCommitExecutor();
    }

    @Async("heldBack")
    public void held(Long id) {
        orders.findById(id).orElseThrow();
    }

    @Async
    public void parcel(Long id) {
        parcels.findById(id).orElseThrow();
    }

    @Async
    public void ticket(String code) {
        tickets.findById(code).orElseThrow();
    }

    @Async
    public void invoice(Long id) {
        invoices.findById(id).orElseThrow();
    }
}

/** The same rows and work where the lookup can come too early. */
@Transactional
class ReportedToo {
    private Parcels parcels;
    private Tickets tickets;
    private Invoices invoices;
    private Orders orders;
    private OtherTasks others;
    private QueryTasks queries;

    public void idOfALibrary() {
        others.parcel(parcels.save(new Parcel()).getId());
    }

    public void idFromTheInsert() {
        Ticket ticket = tickets.save(new Ticket());
        others.ticket(ticket.getCode());
    }

    public void zeroId() {
        others.invoice(invoices.save(new Invoice()).getId());
    }

    public void recursive() {
        Invoice invoice = new Invoice();
        invoice.init(20);
        invoices.save(invoice);
        others.invoice(invoice.getId());
    }

    public void helperLeavesTheId() {
        Order order = new Order();
        note(order);
        queries.withLines(orders.save(order).getId());
    }

    private void note(Order order) {
        order.setNote("new");
    }
}
