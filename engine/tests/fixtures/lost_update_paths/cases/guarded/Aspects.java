package guarded;

import java.lang.annotation.Retention;
import java.lang.annotation.RetentionPolicy;
import java.util.concurrent.locks.ReentrantLock;
import org.aspectj.lang.ProceedingJoinPoint;
import org.aspectj.lang.annotation.Around;
import org.aspectj.lang.annotation.Aspect;
import org.springframework.transaction.annotation.Isolation;
import org.springframework.transaction.annotation.Transactional;

@Aspect
public class Aspects {
    private final ReentrantLock gate = new ReentrantLock();

    @Around("@annotation(guarded.OneAtATime)")
    public Object oneAtATime(ProceedingJoinPoint point) throws Throwable {
        gate.lock();
        try {
            return point.proceed();
        } finally {
            gate.unlock();
        }
    }
}

@Aspect
class Logs {
    @Around("@annotation(logged)")
    public Object log(ProceedingJoinPoint point, Logged logged) throws Throwable {
        System.out.println(logged);
        return point.proceed();
    }
}

@Retention(RetentionPolicy.RUNTIME)
@interface OneAtATime {}

@Retention(RetentionPolicy.RUNTIME)
@interface Logged {}

@Retention(RetentionPolicy.RUNTIME)
@Transactional(isolation = Isolation.SERIALIZABLE)
@interface Strict {}

@Strict
@Retention(RetentionPolicy.RUNTIME)
@interface StrictTwice {}
