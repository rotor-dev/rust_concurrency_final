# Final::Cycles 12/5/26
Name: Roy Torres

ID: 20652746

## Step 0) Feelings are what does the drive of your own calculations.

This feels a bit more overwhelming but does seem like a good way to prepare us to work in actual code bases in which we are tossed in without knowing how anything truly function, debug it, and get it working.

## Step 1) Understand the problem - rewritting in your own words. Understand the constraints, what are the conditions, what are the examples, the data, and the goal. Create an Outline so that other people can work from your writings.

The previous programmer made a job manager that uses first come first served (FIFO) to send jobs to the workers, where the oldest waiting job goes next and if it doesn't fit, everything waits behind it. However, the team reported three issues: it feels like only 1 worker is running, the budget goes over 100 when lots of jobs show up, and jobs stop running if there's a quiet pause, and even though the junior's README says everything works, 7 of the 18 tests failed when I ran cargo test. The service works by having a producer submit jobs at their scheduled times into the dispatch policy, a manager pop the next job that fits, reserve its resources, and send it through a channel to one of the workers, and each worker release that job's resources when it finishes so the manager can send more, with one mutex guarding all the shared state and a condition variable waking the manager whenever a job arrives, a job finishes, or arrivals end. Each run has 1000 jobs, where about 70% are Io jobs costing 10 and about 30% are Cpu jobs costing 35, durations are random with an average of 200 ms, a new job arrives about every 20 ms on average, and there are 8 workers with a budget of 100. The manager must follow five rules: a job takes one worker slot and its cost from the budget the moment it is dispatched (not when it starts running) and keeps them until it finishes, there can never be more than 8 slots or 100 budget reserved, workers run in parallel with each doing one job at a time, every job is dispatched exactly once and finishes, and the manager keeps running through quiet periods and only stops after the producer has submitted all jobs and none are waiting. I am only allowed to change src/solution.rs, since the client's files in src/client/ and src/main.rs cannot be touched. For example, if three Cpu jobs arrive together, the first two fit (35 + 35 = 70) but the third would make 105, so it has to wait, and with first come first served any Io jobs behind it also wait even though 10 would fit in the 30 left over, leaving budget and workers unused. The test output matches all three complaints: in cpu_budget_limits_expensive_tasks Worker 1 starts all 7 jobs one after another while the other workers never run anything, in budget_wait two jobs costing 60 each are dispatched while the budget still says 0/100 because the budget is only counted when a job starts, and in gap and workers_accept_tasks_when_arrivals_are_slower_than_processing the manager quits after the first job finishes and before the next one arrives, so only 1 of 3 jobs runs. The goal is to make the manager follow all 5 rules so every test passes and then make it finish the 1000 jobs faster than the client's Baseline policy, which I plan to do in four cycles: fixing only 1 worker running, fixing the budget going over 100, fixing the stop during quiet pauses, and replacing first come first served with a faster policy that still follows the rules.

## Step 2) Try, Plan, Brainstorm, and Solve. We need to try our best to see how far we can get by trying out different ideas.

### Cycle 2.1: "it feels like only 1 worker is running"
**Attempt:**
**Consultation:**
**Implementation:**

### Cycle 2.2: "the budget goes over 100"
**Attempt:**
**Consultation:**
**Implementation:**

### Cycle 2.3: "jobs stop running if there's a quiet pause"
**Attempt:**
**Consultation:**
**Implementation:**

### Cycle 2.4: making it faster than first come first served
**Attempt:**
**Consultation:**
**Implementation:**

## Step 3) discuss with your classmates

Discussed with

's response:
's response:

## Step 4) Implementation/Reflection
