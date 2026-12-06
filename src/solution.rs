use std::collections::VecDeque;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use crate::client::policy::{Capacity, Policy, WaitingTask};
use crate::client::recording::{Counters, TaskRecord};
use crate::client::workload::{CPU_BUDGET, NUM_WORKERS, Task};
use crate::engine::Pool;

// Backfilling dispatch policy.
// The oldest waiting job (the head) always has first claim. When it does not fit,
// a later job may jump ahead only if, by the expected finish times of the running
// jobs, it does not delay the moment the head can start. That keeps the free
// budget busy (like first-fit) without starving expensive Cpu jobs.
#[derive(Default)]
pub(crate) struct Solution {
    q: VecDeque<WaitingTask>,
    // (expected finish time, cost) of each job this policy has dispatched and
    // that is probably still running. These are estimates: jobs can run long.
    running: Vec<(Duration, u32)>,
}

impl Solution {
    // Drop records of jobs that have already finished. The manager's `free`
    // tells how much is really reserved; when we track more than that, the
    // jobs expected to finish first are the ones most likely already done.
    fn forget_finished(&mut self, f: Capacity) {
        let reserved_slots = NUM_WORKERS - f.slots;
        let reserved_budget = CPU_BUDGET - f.budget;
        self.running.sort_by_key(|&(finish, _)| finish);
        let mut budget: u32 = self.running.iter().map(|&(_, cost)| cost).sum();
        let mut drop = 0;
        while self.running.len() - drop > reserved_slots
            || budget > reserved_budget && drop < self.running.len()
        {
            budget -= self.running[drop].1;
            drop += 1;
        }
        self.running.drain(..drop);
    }

    // Estimated time when the head can start, and the slots and budget that
    // will be left over at that moment after the head takes its share.
    fn head_reservation(&self, f: Capacity, now: Duration, head_cost: u32) -> (Duration, usize, u32) {
        let (mut slots, mut budget) = (f.slots, f.budget);
        let mut start = now;
        for &(finish, cost) in &self.running {
            if slots >= 1 && budget >= head_cost {
                break;
            }
            slots += 1;
            budget += cost;
            start = finish.max(now);
        }
        (start, slots.saturating_sub(1), budget.saturating_sub(head_cost))
    }

    fn take(&mut self, i: usize, now: Duration) -> Option<WaitingTask> {
        let job = self.q.remove(i)?;
        let finish = now + Duration::from_millis(job.task.duration_ms);
        self.running.push((finish, job.task.cpu_cost));
        Some(job)
    }
}

impl Policy for Solution {
    fn push(&mut self, j: WaitingTask) {
        self.q.push_back(j); // arrivals join the back of the line
    }

    fn pop(&mut self, f: Capacity, now: Duration) -> Option<WaitingTask> {
        let head_cost = self.q.front()?.task.cpu_cost;
        self.forget_finished(f);
        if f.fits(&self.q[0]) {
            return self.take(0, now);
        }
        // The head must wait. Let a later job go first only if it fits now and
        // either finishes before the head's reserved start, or uses only what
        // is left over at that start, so the head is never pushed back.
        let (head_start, spare_slots, spare_budget) = self.head_reservation(f, now, head_cost);
        let i = (1..self.q.len()).find(|&i| {
            let job = &self.q[i];
            let ends_in_time = now + Duration::from_millis(job.task.duration_ms) <= head_start;
            let uses_spare = spare_slots >= 1 && job.task.cpu_cost <= spare_budget;
            f.fits(job) && (ends_in_time || uses_spare)
        })?;
        self.take(i, now)
    }

    fn len(&self) -> usize {
        self.q.len()
    }
}

// the engine was missing some stuff so i put it all here, way easier to find :)
impl Solution {
    // the job is just sitting in the channel so why would it use budget. see on_start
    pub(crate) fn on_dispatch(c: &mut Counters, _t: &Task) {
        c.workers_reserved += 1;

        c.cpu_reserved += _t.cpu_cost;
        if c.cpu_reserved > c.peak_cpu {
            c.peak_cpu = c.cpu_reserved;
        }

        c.dispatched += 1;
        if c.workers_reserved > c.peak_workers {
            c.peak_workers = c.workers_reserved;
        }
    }

    pub(crate) fn on_start(c: &mut Counters, _t: &Task) {
        c.started += 1;
    }

    // how many workers and how much budget are free. the min(100) is just so it cant
    // go negative, it never goes over 100 anyway bc the manager checks first lol
    pub(crate) fn free_cap(c: &Counters) -> Capacity {
        Capacity {
            slots: NUM_WORKERS - c.workers_reserved,
            budget: 100 - c.cpu_reserved.min(100),
        }
    }

    // e = nothing waiting, z = producer is done.
    // ALSO stop when every job that came in is finished. jobs come nonstop so that
    // means we are done. this way it never gets stuck at the end!!
    pub(crate) fn should_stop(_c: &Counters, e: bool, z: bool) -> bool {
        //let d = c.completed > 0 && c.completed == c.arrived;
        e && z
    }

    // every worker grabs the next job and runs it. while let is shorter than a loop
    // and the lock is only held for like a nanosecond while it grabs the job
    pub(crate) fn run_worker(
        w: usize,
        rx: Arc<Mutex<mpsc::Receiver<WaitingTask>>>,
        p: Arc<Pool>,
    ) -> Vec<TaskRecord> {
        let mut v = Vec::new();
        loop {
            let msg = { rx.lock().unwrap().recv() };
            let Ok(x) = msg else { break };
            let t = x.task;
            let a = p.start_task(w, &t);
            t.run();
            let b = p.finish_task(w, &t);
            v.push(TaskRecord {
                id: t.id,
                kind: t.kind,
                worker_id: w,
                cpu_cost: t.cpu_cost,
                requested_duration_ms: t.duration_ms,
                arrival: x.arrived_at,
                start: a - p.origin(),
                finish: b - p.origin(),
            });
        }
        v
    }
}
