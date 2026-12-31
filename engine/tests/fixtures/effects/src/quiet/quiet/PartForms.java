package quiet;

import com.google.common.collect.Lists;
import java.util.ArrayList;
import java.util.Iterator;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.springframework.data.repository.Repository;

/** A part taken by its index, sent from a full buffer, rebuilt from a part or held in an array is still one part. */
public class PartForms {
    public interface Customer {
        Long id();

        List<Long> orderIds();
    }

    public interface JobRepository extends Repository<Note, Long> {
        List<Long> findByIdIn(List<Long> ids);

        List<Long> findAllIn(Set<Long> ids);

        void deleteByIdIn(List<Long> ids);

        void deleteAllOf(Long[] ids);

        List<Long> findAllNamed(Map<String, List<Long>> named);

        List<Long> findByOwner(Long owner);

        List<Long> findByAppIdIn(List<Long> ids);

        List<Long> findByJobIdIn(List<Long> ids);
    }

    private final JobRepository repository;

    public PartForms(JobRepository repository) {
        this.repository = repository;
    }

    static List<Long[]> batch(List<Long> all, int size) {
        return null;
    }

    public void byIndex(List<Long> ids) {
        List<List<Long>> parts = Lists.partition(ids, 500);
        for (int at = 0; at < parts.size(); at++) {
            repository.findByIdIn(parts.get(at));
        }
    }

    public void itemOfIndexedPart(List<Long> ids) {
        List<List<Long>> parts = Lists.partition(ids, 500);
        for (int at = 0; at < parts.size(); at++) {
            repository.findByOwner(parts.get(at).get(0));
        }
    }

    public void listOfIndexedItem(List<Customer> customers) {
        for (int at = 0; at < customers.size(); at++) {
            repository.findByIdIn(customers.get(at).orderIds());
        }
    }

    public void partByReference(List<Long> ids) {
        Lists.partition(ids, 500).forEach(repository::deleteByIdIn);
    }

    public void fullBuffer(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (buffer.size() == 500) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
        repository.deleteByIdIn(buffer);
    }

    public void bufferOfOneItem(List<Long> ids) {
        for (Long id : ids) {
            List<Long> buffer = new ArrayList<>();
            buffer.add(id);
            repository.findByIdIn(buffer);
        }
    }

    public void bufferSentEveryPass(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            repository.deleteByIdIn(buffer);
            buffer.clear();
        }
    }

    public void bufferSentAtOne(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (buffer.size() == 1) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSentAboveZero(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (buffer.size() > 0) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSentWhenNotEmpty(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (!buffer.isEmpty()) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSentPastASkip(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            if (id == null) {
                continue;
            }
            buffer.add(id);
            repository.deleteByIdIn(buffer);
        }
    }

    public void bufferSentUnlessLast(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (id != 0L) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSkippedByContinue(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (id > 0) {
                continue;
            }
            repository.deleteByIdIn(buffer);
            buffer.clear();
        }
    }

    public void partAddedEachPass(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.addAll(List.of(id, id));
            repository.deleteByIdIn(buffer);
            buffer.clear();
        }
    }

    public void bufferInNestedLoopSentEveryPass(List<List<Long>> groups) {
        List<Long> buffer = new ArrayList<>();
        for (List<Long> group : groups) {
            for (Long id : group) {
                buffer.add(id);
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSentPerGroup(List<List<Long>> groups) {
        List<Long> buffer = new ArrayList<>();
        for (List<Long> group : groups) {
            for (Long id : group) {
                buffer.add(id);
            }
            repository.deleteByIdIn(buffer);
            buffer.clear();
        }
    }

    public void bufferSentAtOneInWhile(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        Iterator<Long> rest = ids.iterator();
        while (rest.hasNext()) {
            buffer.add(rest.next());
            if (buffer.size() == 1) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void bufferSentAfterEmptyContinue(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            buffer.add(id);
            if (buffer.isEmpty()) {
                continue;
            }
            repository.deleteByIdIn(buffer);
            buffer.clear();
        }
    }

    public void bufferOfFailuresSentFull(List<Long> ids) {
        List<Long> buffer = new ArrayList<>();
        for (Long id : ids) {
            try {
                Math.negateExact(id);
            } catch (RuntimeException e) {
                buffer.add(id);
            }
            if (buffer.size() >= 500) {
                repository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
    }

    public void partPutEachPass(List<Long> ids) {
        Map<String, List<Long>> named = new HashMap<>();
        for (List<Long> part : Lists.partition(ids, 500)) {
            named.put("ids", part);
            repository.findAllNamed(named);
        }
    }

    public void listFromPart(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            List<Long> ids = new ArrayList<>();
            for (Customer customer : part) {
                ids.add(customer.id());
            }
            repository.findByIdIn(ids);
        }
    }

    public void setFromPart(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            Set<Long> ids = new HashSet<>();
            part.forEach(customer -> ids.add(customer.id()));
            repository.findAllIn(ids);
        }
    }

    public void queryWhileFilling(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            List<Long> ids = new ArrayList<>();
            for (Customer customer : part) {
                ids.add(customer.id());
                repository.findByIdIn(ids);
            }
        }
    }

    public void listOfEachCustomer(List<Customer> customers) {
        for (Customer customer : customers) {
            List<Long> ids = new ArrayList<>();
            for (Long order : customer.orderIds()) {
                ids.add(order);
            }
            repository.findByIdIn(ids);
        }
    }

    public void sliceByPage(List<Long> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            repository.findByIdIn(ids.subList(page * 500, Math.min((page + 1) * 500, ids.size())));
        }
    }

    public void sliceByPageInLocals(List<Long> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            int from = page * 500;
            int to = Math.min(from + 500, ids.size());
            repository.findByIdIn(ids.subList(from, to));
        }
    }

    public void sliceOfOnePerPage(List<Long> ids) {
        for (int page = 0; page < ids.size(); page++) {
            repository.findByIdIn(ids.subList(page, page + 1));
        }
    }

    public void sliceTimesOne(List<Long> ids) {
        for (int page = 0; page < ids.size(); page++) {
            repository.findByIdIn(ids.subList(page * 1, (page + 1) * 1));
        }
    }

    public void oneItemOfEachPage(List<Long> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            repository.findByIdIn(ids.subList(page * 500, page * 500 + 1));
        }
    }

    public void startMovesToEnd(List<Long> ids) {
        for (int from = 0, to; from < ids.size(); from = to) {
            to = Math.min(from + 500, ids.size());
            repository.findByIdIn(ids.subList(from, to));
        }
    }

    public void startMovesByOne(List<Long> ids) {
        for (int from = 0, to; from < ids.size(); from = to) {
            to = from + 1;
            repository.findByIdIn(ids.subList(from, to));
        }
    }

    public void arrayPartInLambda(List<Long> ids) {
        batch(ids, 100).forEach(part -> repository.deleteAllOf(part));
    }

    public void arrayPartInLoop(List<Long> ids) {
        for (Long[] part : batch(ids, 100)) {
            repository.deleteAllOf(part);
        }
    }

    public void itemOfArrayPart(List<Long> ids) {
        for (Long[] part : batch(ids, 100)) {
            repository.findByOwner(part[0]);
        }
    }

    public void rowsOfPart(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            List<Long> jobs = repository.findByAppIdIn(part);
            repository.findByJobIdIn(jobs);
        }
    }

    public void eachRowOfPart(List<Long> ids) {
        for (List<Long> part : Lists.partition(ids, 500)) {
            for (Long job : repository.findByAppIdIn(part)) {
                repository.findByOwner(job);
            }
        }
    }

    public void rowsOfEachItem(List<Long> ids) {
        for (Long id : ids) {
            List<Long> jobs = repository.findByOwner(id);
            repository.findByJobIdIn(jobs);
        }
    }
}
