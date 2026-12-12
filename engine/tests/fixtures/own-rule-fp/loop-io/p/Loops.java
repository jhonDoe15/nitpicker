package p;

import java.util.List;

public class Loops {
    private final AdjustmentDao adjustmentDao;
    private final ItemDao itemDao;

    Loops(AdjustmentDao adjustmentDao, ItemDao itemDao) {
        this.adjustmentDao = adjustmentDao;
        this.itemDao = itemDao;
    }

    void factories(List<Item> items, NetworkClient client) {
        for (Item item : items) {
            Adjustment adjustment = adjustmentDao.createAdjustment();
            adjustment.init(item);
            client.poll(10L);
            client.wakeup();
        }
    }

    void accessors(List<String> urls) throws Exception {
        for (String url : urls) {
            JarConnection connection = open(url);
            use(connection.jarFile());
            connection.setUseCaches(false);
        }
    }

    void queries(List<Item> items) {
        for (Item item : items) {
            itemDao.findById(item.id());
            itemDao.releaseStockLock(item.id());
            itemDao.createOrder(item);
        }
    }

    JarConnection open(String url) {
        return null;
    }

    void use(Object value) {}

    interface Item {
        String id();
    }

    interface Adjustment {
        void init(Item item);
    }

    interface AdjustmentDao {
        Adjustment createAdjustment();
    }

    interface ItemDao {
        Item findById(String id);

        void releaseStockLock(String id);

        void createOrder(Item item);
    }

    interface NetworkClient {
        void poll(long timeout);

        void wakeup();
    }

    interface JarConnection {
        Object jarFile();

        void setUseCaches(boolean use);
    }
}
