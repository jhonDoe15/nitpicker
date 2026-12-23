package p;

import io.awspring.cloud.sqs.operations.SqsOperations;
import org.apache.kafka.clients.producer.ProducerRecord;
import org.springframework.amqp.core.AmqpTemplate;
import org.springframework.beans.factory.annotation.Value;
import org.springframework.jms.core.JmsOperations;
import org.springframework.kafka.core.KafkaOperations;

public class Sends {
    private KafkaOperations<String, String> kafka;
    private JmsOperations jms;
    private AmqpTemplate rabbit;
    private SqsOperations sqs;
    private final String audit;

    @Value("${app.other}")
    private String other;

    @Value("${app.audit}.${env}")
    private String composite;

    @Value("${app.audit}")
    private String changed;

    public Sends(@Value("${app.audit}") String audit) {
        this.audit = audit;
    }

    public void constant(String body) {
        kafka.send(Inbox.ORDERS, body);
    }

    public void helper(String body) {
        constant(body);
    }

    public void record(String body) {
        kafka.send(new ProducerRecord<>("orders", body));
    }

    public void placeholder(String body) {
        kafka.send(audit, body);
    }

    public void mail(String body) {
        jms.convertAndSend("mailbox", body);
    }

    public void queue(String body) {
        rabbit.convertAndSend("jobs", body);
    }

    public void defaultExchange(String body) {
        rabbit.convertAndSend("", "jobs", body);
    }

    public void handled(String body) {
        kafka.send("handled", body);
    }

    public void composite(String body) {
        kafka.send(composite, body);
    }

    public void literalPlaceholder(String body) {
        kafka.send("${app.audit}", body);
    }

    public void givenOrConstant(String topic, String body) {
        kafka.send(topic != null ? topic : "orders", body);
    }

    public void defaulted(String topic, String body) {
        if (topic == null) {
            topic = "orders";
        }
        kafka.send(topic, body);
    }

    public void reassigned(String body) {
        kafka.send(changed, body);
    }

    public void change(String topic) {
        changed = topic;
    }

    public void upload(String body) {
        sqs.send("uploads", body);
    }

    public void unread(String body) {
        kafka.send("elsewhere", body);
    }

    public void otherPlaceholder(String body) {
        kafka.send(other, body);
    }

    public void parameter(String topic, String body) {
        kafka.send(topic, body);
    }

    public void eitherTopic(boolean first, String body) {
        kafka.send(first ? "orders" : "elsewhere", body);
    }

    public void paused(String body) {
        kafka.send("paused", body);
    }

    public void otherBroker(String body) {
        jms.convertAndSend("orders", body);
    }

    public void exchange(String body) {
        rabbit.convertAndSend("events", "jobs", body);
    }

    public void answered(String body) {
        rabbit.convertSendAndReceive("jobs", body);
    }
}
