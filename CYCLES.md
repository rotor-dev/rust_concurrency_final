# Final::Cycles 12/5/26
Name: Roy Torres

ID: 20652746

## Step 0) Feelings are what does the drive of your own calculations.

This feels a bit more overwhelming but does seem like a good way to prepare us to work in actual code bases in which we are tossed in without knowing how anything truly function, debug it, and get it working.

## Step 1) Understand the problem - rewritting in your own words. Understand the constraints, what are the conditions, what are the examples, the data, and the goal. Create an Outline so that other people can work from your writings.

The previous programmer made a job manager that uses first come first served (FIFO) to send jobs to the workers, where the oldest waiting job goes next and if it doesn't fit, everything waits behind it. However, the team reported three issues: it feels like only 1 worker is running, the budget goes over 100 when lots of jobs show up, and jobs stop running if there's a quiet pause, and even though the junior's README says everything works, 7 of the 18 tests failed when I ran cargo test. The service works by having a producer submit jobs at their scheduled times into the dispatch policy, a manager pop the next job that fits, reserve its resources, and send it through a channel to one of the workers, and each worker release that job's resources when it finishes so the manager can send more, with one mutex guarding all the shared state and a condition variable waking the manager whenever a job arrives, a job finishes, or arrivals end. Each run has 1000 jobs, where about 70% are Io jobs costing 10 and about 30% are Cpu jobs costing 35, durations are random with an average of 200 ms, a new job arrives about every 20 ms on average, and there are 8 workers with a budget of 100. The manager must follow five rules: a job takes one worker slot and its cost from the budget the moment it is dispatched (not when it starts running) and keeps them until it finishes, there can never be more than 8 slots or 100 budget reserved, workers run in parallel with each doing one job at a time, every job is dispatched exactly once and finishes, and the manager keeps running through quiet periods and only stops after the producer has submitted all jobs and none are waiting. I am only allowed to change src/solution.rs, since the client's files in src/client/ and src/main.rs cannot be touched. For example, if three Cpu jobs arrive together, the first two fit (35 + 35 = 70) but the third would make 105, so it has to wait, and with first come first served any Io jobs behind it also wait even though 10 would fit in the 30 left over, leaving budget and workers unused. The test output matches all three complaints: in cpu_budget_limits_expensive_tasks Worker 1 starts all 7 jobs one after another while the other workers never run anything, in budget_wait two jobs costing 60 each are dispatched while the budget still says 0/100 because the budget is only counted when a job starts, and in gap and workers_accept_tasks_when_arrivals_are_slower_than_processing the manager quits after the first job finishes and before the next one arrives, so only 1 of 3 jobs runs. The goal is to make the manager follow all 5 rules so every test passes and then make it finish the 1000 jobs faster than the client's Baseline policy, which I plan to do in four cycles: fixing only 1 worker running, fixing the budget going over 100, fixing the stop during quiet pauses, and replacing first come first served with a faster policy that still follows the rules.

## Step 2) Try, Plan, Brainstorm, and Solve. We need to try our best to see how far we can get by trying out different ideas.

The cycles are numbered by the order of the complaints, but I actually worked on them in the order 2.3 → 2.2 → 2.1 → 2.4.

### Cycle 2.1: "it feels like only 1 worker is running"

**Attempt:**
After fixing 2.3 and 2.2, all 17 tests passed, but I checked whether the one-worker problem was really gone by printing which worker started each job in cpu_budget_limits_expensive_tasks. Every START line still came from the same worker, so the bug was still there even though no test failed anymore. The test had only failed before because the budget bug let too many jobs through. In run_worker the loop is `while let Ok(x) = rx.lock().unwrap().recv()`, and I didn't understand why one worker would keep getting every job when 8 threads were spawned.

**Consultation:**
I asked Claude, which explained it as 8 workers sharing one mailbox key. rx.lock() returns a guard, and in a while let the temporary guard stays alive until the end of the loop body, which includes t.run(). So one worker takes the key, takes a job, and keeps holding the key the whole time it runs the job, while the other 7 wait. As soon as it finishes it grabs the key again for the next job. This is the same thing I wrote about in Day 25: release the lock at the end of a small block before doing the work.

**Implementation:**
I replaced the while let with a loop that takes the job inside its own block, `let msg = { rx.lock().unwrap().recv() };`, so the guard is dropped before the job runs, then `let Ok(x) = msg else { break };` to stop when the channel closes. Before, one worker started all 7 jobs one after another (about 143 ms). After, different workers start them two at a time at 0, 20, 40 and 60 ms (two at a time because 35 + 35 = 70 fits but a third would be 105), finishing in about 80 ms. All 17 tests still pass. This bug passed every test, so passing tests did not prove the code was correct.

### Cycle 2.2: "the budget goes over 100"

**Attempt:**
The test logs showed two jobs costing 60 each being dispatched while the budget still said 0/100. My first idea was to use clamp instead of .min(100) in free_cap. My second idea was that maybe the cost was being added to the budget when it should have been subtracted.

**Consultation:**
I asked Claude about both ideas. Clamp and .min do the same thing here: they only hide the number so it looks like it's under 100, and they don't fix why the number is wrong. Adding is also correct, since cpu_reserved counts budget in use: it goes up when a job takes budget and finish_task in engine.rs subtracts it when the job ends. The real problem is when the budget is added. on_dispatch takes the worker slot, but on_start takes the budget, so between dispatch and start the job sits in the channel and the manager thinks that budget is still free. Rule #1 in CLIENT.md says the slot and the cost are both reserved the moment the job is dispatched.

**Implementation:**
I moved the cpu_reserved and peak_cpu lines from on_start into on_dispatch, so on_start only counts started jobs. Tests went from 13 passed / 4 failed to all 17 passing, including budget_wait, wake, bad_policy and cpu_budget_limits_expensive_tasks.

### Cycle 2.3: "jobs stop running if there's a quiet pause"

**Attempt:**
Looking at solution.rs, I already saw an issue with should_stop. It returns e && (z || d), where e means nothing is waiting, z means the producer is done, and d means every job that arrived has finished. Because of the ||, the manager stops whenever nothing is waiting and every arrived job is done, even if the producer still has jobs to send. So any quiet pause between arrivals ends the run early. My first idea was to change d to c.completed == 0. But at time 0 nothing has arrived or finished, so d would be true right away and the manager would stop before the first job showed up. My second idea was to change the || to && so it's e && z && d, since even after the producer is done some jobs might still be running.

**Consultation:**
I asked Claude about e && z && d. It pointed out that with an empty workload, completed stays 0, so d is never true and the manager waits forever. The test empty_queue_shuts_down_cleanly checks exactly this. It also explained that in CLIENT.md, "waiting" means waiting to be dispatched, not running. Once every job has been handed out, the manager's job is done, and run_workload waits for the workers to finish with join(). Rule #5 only says to stop after the producer has submitted every job and no job is waiting, which is just e && z.

**Implementation:**
I changed should_stop to return e && z and renamed the unused c to _c, since engine.rs still passes it. Tests went from 10 passed / 7 failed to 13 passed / 4 failed. gap, workers_accept_tasks_when_arrivals_are_slower_than_processing, and producer_follows_a_scheduled_arrival_time now pass. The 4 still failing show the budget bug (two cost-60 jobs dispatched with the budget at 0/100) and one worker doing every job, which are Cycles 2.2 and 2.1.

### Cycle 2.4: making it faster than first come first served

**Attempt 1:**
pop only looked at the front of the queue, and if that job didn't fit it returned None and everything waited behind it, even when a cheaper job further back would fit. My idea was to use a loop instead: go through the queue from oldest to newest and return the first job that fits, so a 10-cost Io job can go ahead when a 35-cost Cpu job at the front doesn't fit.

**Consultation:**
I asked Claude whether a loop would be better. It agreed that looking further back fixes the head-of-line blocking, and suggested self.q.remove(i) to take the job out of the VecDeque. It also warned me to think about what happens to Cpu jobs if cheap Io jobs (70% of arrivals) can always go first.

**Implementation:**
I replaced the front check with `for (i, job) in self.q.iter().enumerate()` that returns `self.q.remove(i)` for the first job that fits. All 17 tests still pass. On the same 1000 jobs with compare_solution_with_baseline:

| | Total time | Io avg wait | Cpu avg wait | Cpu worst wait |
|---|---|---|---|---|
| Baseline (first come first served) | 37.7 s | 8.9 s | 8.8 s | 16.8 s |
| My loop (first job that fits) | 38.5 s (2% slower) | 3.8 s | 10.9 s | 17.9 s |

Io jobs waited less than half as long, but Cpu jobs waited longer and the whole run finished later. Whenever 35 budget frees up, an Io job slips in first, so Cpu jobs keep getting skipped, pile up, and finish at the very end. This is starvation, and it shows the loop alone is not enough. The next attempt needs to let Io jobs skip ahead without starving Cpu jobs.

**Attempt 2 (brainstorm):**
My loop worked, since every job finished and every test passed, but it was slower than Baseline, so I brainstormed a better way to manage the jobs. The two ideas I considered were letting a job skip the front one only if the front job hasn't waited too long, or making sure a skipped job never uses budget the front job is about to need.

**Consultation:**
I went with the second idea, and since I was short on time with another report, Claude implemented it for me. The method is called backfilling. The oldest job in line always has first claim. If it doesn't fit, the policy uses the expected finish time of each running job (dispatch time + duration) to estimate when enough budget and a worker will be free for the oldest job. A later job can jump ahead only if it fits now and either finishes before that time or only uses budget the oldest job won't need, so the oldest job is never pushed back. This keeps the leftover budget busy like my loop did, but Cpu jobs can't be starved. Jaime's group found the same thing: their first-fit was also slower than Baseline, and backfilling is what finally beat it. The final implementation and results are in Step 4.

## Step 3) discuss with your classmates

Discussed with Jaime Carrizales

Jaime's response: For our first attempt I ran the original tests just to see what was wrong with the program. We got 10 passed, 7 failed and 1 ignored. Looking at the output we saw that multiple jobs were being dispatched while the budget was still showing zero and the program was stopping before all the jobs arrived. Like we previously mentioned we need to count the budget when the job is dispatched and release it when the job is done instead of counting it when it starts running. Our first idea was to move the budget calculation to dispatch and see if that fixes some of the issues. After making this change we ran the tests again and got 14 passed, 3 failed and 1 ignored. This fixed four of the issues we had so now we wanted to tackle the manager stopping early. We saw that the program was stopping after completing the first job even though there were more jobs that were supposed to arrive. The `should_stop()` function checks if the jobs that arrived are completed but that doesn't mean all the jobs have arrived yet. We changed the function so that the manager only stops when the producer is done, the queue is empty and all the work is completed. After this we got 17 passed, 0 failed and 1 ignored. Now this is where I got stuck a little bit because even though all the tests were passing we still had the problem mentioned in the README about only one worker running at a time. We noticed that the problem was because the lock stays held while the job is running. We thought about separating the part where the worker receives the job from the part where it actually runs the job so that the other workers can grab jobs too. After doing this we ran the tests again and got 17 passed, 0 failed and 1 ignored. The tests finished in 0.52 seconds which was faster than before. Now that we had fixed the reported bugs we wanted to improve how the jobs are picked from the queue. The problem was that if the first job didn't fit the available budget then all the other jobs would have to wait even if some of those jobs could fit. We read that the client allows us to pick jobs in any order as long as they fit the available capacity. So we thought about going through the queue and picking the first job that fits instead of only checking the front. We changed the `pop()` function to do this and ran the tests again and all 17 passed. Now we wanted to make our own tests to make sure that the workers can actually run at the same time and that the new `pop()` function can skip over jobs that don't currently fit. We looked at some of the tests that were already provided and used similar functions to make our own tests. I also decided to ask AI to help provide some tests because I honestly didn't really know how to test these two things and wanted to see how they could be implemented. We added two tests at the bottom of `tests.rs` without changing any of the existing tests. After running everything we got 19 passed, 0 failed and 1 ignored. Both of our new tests passed. We then wanted to compare the speed of our solution with Baseline. We ran the performance comparison twice and both tests passed with all 1000 jobs completed but our solution was 0.99% slower the first time and 2.74% slower the second time. So we decided to try prioritizing jobs with longer durations so that they could start earlier instead of leaving them until the end. We changed the `pop()` function again and all 19 tests passed but the performance comparison showed that our solution was now 3.04% slower than Baseline. Since prioritizing longer jobs didn't improve the speed we tried prioritizing jobs based on their cost instead. The jobs that cost 35 take up more of the budget so I wanted to try running those earlier while still allowing smaller jobs to run when they fit. We changed the `pop()` function again and the comparison test passed but our solution was still 4.71% slower than Baseline. Even though our program was working we were still not fast enough. We decided to do a little bit of research and came across something called backfilling which uses estimated completion times to decide when other jobs can run. The main idea is to keep track of when each running job is expected to finish by adding its duration to the current time when it gets dispatched. This helps us estimate when enough budget will become available for the first job and decide if another job can run in the meantime. The way we implemented backfilling was by adding a vector to keep track of the estimated finish times and costs of the running jobs. If the first job fits then it gets picked, but if it doesn't fit the program looks for another job that can finish before the first job is expected to run or can run using the extra budget without delaying it. These are still estimates since jobs might not finish exactly when expected. We also added a third test with the help of AI to check that a shorter job can be picked while a longer job that could delay the first job is not picked. Backfilling was a little hard for me to understand and implement so we got some help from Google as well as ChatGPT for more explanation on how it works. It also reminded me of some of the scheduling algorithms we learned in my Operating Systems class. At first we were doing something similar to FIFO and now we were looking at the duration of jobs which reminded me of Shortest Job First and Shortest Remaining Time. They aren't exactly the same as backfilling but I noticed some similarities between them. After implementing backfilling we ran the performance comparison again and finally got a positive result. Baseline finished in 41.855 seconds and our solution finished in 38.581 seconds. We saved 3.274 seconds which is a 7.82% improvement and all 1000 jobs were completed successfully.
's response:

## Step 4) Implementation/Reflection

**Final implementation (src/solution.rs):**
- `run_worker`: the job is taken out of the channel inside its own block, so the lock is released before the job runs and all 8 workers can work in parallel (Cycle 2.1).
- `on_dispatch`: the job's cost is reserved the moment it is dispatched, together with its worker slot, so the budget can never go over 100 (Cycle 2.2).
- `should_stop`: the manager stops only when nothing is waiting and the producer is done (`e && z`), so quiet pauses no longer end the run (Cycle 2.3).
- `pop`: backfilling, implemented by Claude (Cycle 2.4). The policy keeps a list of (expected finish time, cost) for jobs it has dispatched. On each pop, `forget_finished` drops entries for jobs that have already finished, by comparing the list with the real free capacity the manager passes in. If the oldest job fits, it goes. If not, `head_reservation` walks the running jobs in order of expected finish to find when the oldest job can start and what will be left over then, and a later job is picked only if it fits now and finishes before that time or fits in the leftover. The finish times are only estimates, since a job can run longer than expected, but the real capacity check from the manager always decides what fits.

**Results:**
All 17 tests pass (from 10 passed / 7 failed at the start). On the same 1000 jobs with compare_solution_with_baseline:

| Run | Baseline | My solution | Time saved |
|---|---|---|---|
| 1 | 44.787 s | 40.585 s | 9.38% faster |
| 2 | 37.773 s | 34.705 s | 8.12% faster |

| (Run 2) | Io avg wait | Cpu avg wait | Cpu worst wait |
|---|---|---|---|
| Baseline | 9.1 s | 9.1 s | 18.7 s |
| First-fit loop (Attempt 1, earlier run) | 3.8 s | 10.9 s | 17.9 s |
| Backfilling (final) | 6.8 s | 7.6 s | 15.6 s |

With backfilling, both kinds of job wait less than with Baseline, and Cpu jobs are no longer starved the way they were with my loop.

**Reflection:**
