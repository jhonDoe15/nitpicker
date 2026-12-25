package p;

import java.util.ArrayList;
import java.util.HashSet;
import java.util.List;
import java.util.Set;

interface Customer {
    String id();

    List<String> orderIds();
}

interface JobRepository {
    List<String> findByIdIn(List<String> ids);

    List<String> findAllIn(Set<String> ids);

    void deleteByIdIn(List<String> ids);

    void deleteAllOf(String[] ids);

    List<String> findByOwner(String owner);

    List<String> findByAppIdIn(List<String> ids);

    List<String> findByJobIdIn(List<String> ids);
}

final class Lists {
    static <T> List<List<T>> partition(List<T> all, int size) {
        return null;
    }
}

class QuietForms {
    private static final int SIZE = 500;
    private JobRepository jobRepository;

    static List<String[]> batch(List<String> all, int size) {
        return null;
    }

    void byIndex(List<String> ids) {
        List<List<String>> parts = Lists.partition(ids, 500);
        for (int at = 0; at < parts.size(); at++) {
            jobRepository.findByIdIn(parts.get(at));
        }
    }

    void partByReference(List<String> ids) {
        Lists.partition(ids, 500).forEach(jobRepository::deleteByIdIn);
    }

    void partByReferenceFromAVariable(List<String> ids) {
        List<List<String>> parts = Lists.partition(ids, 500);
        parts.stream().map(jobRepository::findByIdIn).toList();
        Lists.partition(ids, 500).stream().map(jobRepository::findByIdIn).toList();
    }

    void fullBuffer(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() == 500) {
                jobRepository.deleteByIdIn(buffer);
                buffer.clear();
            }
        }
        jobRepository.deleteByIdIn(buffer);
    }

    void fullBufferInALambda(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        ids.forEach(id -> {
            buffer.add(id);
            if (buffer.size() >= SIZE) {
                jobRepository.deleteByIdIn(new ArrayList<>(buffer));
                buffer.clear();
            }
        });
    }

    void listFromPart(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            List<String> ids = new ArrayList<>();
            for (Customer customer : part) {
                ids.add(customer.id());
            }
            jobRepository.findByIdIn(ids);
        }
    }

    void setFromPart(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            Set<String> ids = new HashSet<>();
            part.forEach(customer -> ids.add(customer.id()));
            jobRepository.findAllIn(ids);
        }
    }

    void sliceByPage(List<String> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            jobRepository.findByIdIn(ids.subList(page * 500, Math.min((page + 1) * 500, ids.size())));
        }
    }

    void sliceByPageInLocals(List<String> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            int from = page * SIZE;
            int to = Math.min(from + SIZE, ids.size());
            jobRepository.findByIdIn(ids.subList(from, to));
        }
    }

    void startMovesToEnd(List<String> ids) {
        for (int from = 0, to; from < ids.size(); from = to) {
            to = Math.min(from + 500, ids.size());
            jobRepository.findByIdIn(ids.subList(from, to));
        }
    }

    void arrayPartInLambda(List<String> ids) {
        batch(ids, 100).forEach(part -> jobRepository.deleteAllOf(part));
    }

    void arrayPartInLoop(List<String> ids) {
        for (String[] part : batch(ids, 100)) {
            jobRepository.deleteAllOf(part);
        }
    }

    void rowsOfPart(List<String> ids) {
        for (List<String> part : Lists.partition(ids, 500)) {
            List<String> jobs = jobRepository.findByAppIdIn(part);
            jobRepository.findByJobIdIn(jobs);
        }
    }

    void changedRowsOfPart(List<String> ids) {
        for (List<String> part : Lists.partition(ids, 500)) {
            List<String> jobs = jobRepository.findByAppIdIn(part).stream().map(String::trim).toList();
            jobRepository.findByJobIdIn(jobs);
        }
    }
}

class LoudForms {
    private static final int SIZE = 500;
    private JobRepository jobRepository;

    static List<String[]> nextRows() {
        return null;
    }

    static List<String[]> batch(List<String> all, int size) {
        return null;
    }

    void itemOfIndexedPart(List<String> ids) {
        List<List<String>> parts = Lists.partition(ids, 500);
        for (int at = 0; at < parts.size(); at++) {
            jobRepository.findByOwner(parts.get(at).get(0)); // loud
        }
    }

    void listOfIndexedItem(List<Customer> customers) {
        for (int at = 0; at < customers.size(); at++) {
            jobRepository.findByIdIn(customers.get(at).orderIds()); // loud
        }
    }

    void listOfEachItemByReference(List<Customer> customers) {
        customers.stream().map(Customer::orderIds).forEach(jobRepository::deleteByIdIn); // loud
    }

    void itemByReference(List<String> ids) {
        ids.forEach(jobRepository::findByOwner); // loud
    }

    void bufferSentEveryPass(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            jobRepository.deleteByIdIn(buffer); // loud
        }
    }

    void bufferOfOne(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() >= 1) {
                jobRepository.deleteByIdIn(buffer); // loud
                buffer.clear();
            }
        }
    }

    void bufferNeverCleared(List<String> ids) {
        List<String> buffer = new ArrayList<>();
        for (String id : ids) {
            buffer.add(id);
            if (buffer.size() > 500) {
                jobRepository.deleteByIdIn(buffer); // loud
            }
        }
    }

    void bufferOfOneItem(List<String> ids) {
        for (String id : ids) {
            List<String> buffer = new ArrayList<>();
            buffer.add(id);
            jobRepository.findByIdIn(buffer); // loud
        }
    }

    void queryWhileFilling(List<Customer> customers) {
        for (List<Customer> part : Lists.partition(customers, 500)) {
            List<String> ids = new ArrayList<>();
            for (Customer customer : part) {
                ids.add(customer.id());
                jobRepository.findByIdIn(ids); // loud
            }
        }
    }

    void listOfEachCustomer(List<Customer> customers) {
        for (Customer customer : customers) {
            List<String> ids = new ArrayList<>();
            for (String order : customer.orderIds()) {
                ids.add(order);
            }
            jobRepository.findByIdIn(ids); // loud
        }
    }

    void listFilledFromMoreThanThePart(List<Customer> customers) {
        for (Customer customer : customers) {
            List<String> ids = new ArrayList<>();
            ids.add(customer.id());
            jobRepository.findByIdIn(ids); // loud
        }
    }

    void sliceOfOnePerPage(List<String> ids) {
        for (int page = 0; page < ids.size(); page++) {
            jobRepository.findByIdIn(ids.subList(page, page + 1)); // loud
        }
    }

    void sliceTimesOne(List<String> ids) {
        for (int page = 0; page < ids.size(); page++) {
            jobRepository.findByIdIn(ids.subList(page * 1, (page + 1) * 1)); // loud
        }
    }

    void oneItemOfEachPage(List<String> ids, int pages) {
        for (int page = 0; page < pages; page++) {
            jobRepository.findByIdIn(ids.subList(page * 500, page * 500 + 1)); // loud
        }
    }

    void startMovesByOne(List<String> ids) {
        for (int from = 0, to; from < ids.size(); from = to) {
            to = from + 1;
            jobRepository.findByIdIn(ids.subList(from, to)); // loud
        }
    }

    void itemOfArrayPart(List<String> ids) {
        for (String[] part : batch(ids, 100)) {
            jobRepository.findByOwner(part[0]); // loud
        }
    }

    void arrayRow() {
        for (String[] row : nextRows()) {
            jobRepository.deleteAllOf(row); // loud
        }
    }

    void eachRowOfPart(List<String> ids) {
        for (List<String> part : Lists.partition(ids, 500)) {
            for (String job : jobRepository.findByAppIdIn(part)) {
                jobRepository.findByOwner(job); // loud
            }
        }
    }

    void rowsOfEachItem(List<String> ids) {
        for (String id : ids) {
            List<String> jobs = jobRepository.findByOwner(id); // loud
            jobRepository.findByJobIdIn(jobs); // loud
        }
    }
}
