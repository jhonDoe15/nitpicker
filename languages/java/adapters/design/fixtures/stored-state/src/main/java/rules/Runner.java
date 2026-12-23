package rules;

public class Runner {
  boolean run(Job job) {
    return job.active() && job.size() > 1 && job.getStatus() != null && job.tries() < job.LIMIT;
  }
}
