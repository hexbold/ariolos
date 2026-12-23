//! Independent pieces of work on several cores.

use std::sync::atomic::{AtomicUsize, Ordering};

/// Most cores one engraving uses.
const MOST: usize = 8;
/// Stack of a helper thread: as much as the main thread has.
const STACK: usize = 8 * 1024 * 1024;

/// `f` of every item, in the order of the items. `f` may depend on nothing but its item, so the
/// result is the same on one core and on many. Where no thread can be started, this one does
/// all of the work.
pub(crate) fn map<T: Sync, R: Send>(items: &[T], f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get()).min(MOST).min(items.len());
    if cores < 2 {
        return items.iter().map(f).collect();
    }
    let next = AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(i) else { return done };
            done.push((i, f(item)));
        }
    };
    let mut done = std::thread::scope(|scope| {
        let helpers: Vec<_> =
            (1..cores).map_while(|_| std::thread::Builder::new().stack_size(STACK).spawn_scoped(scope, work).ok()).collect();
        let mut done = work();
        for helper in helpers {
            match helper.join() {
                Ok(more) => done.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_unstable_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn keeps_the_order_of_the_items() {
        let items: Vec<u64> = (0..500).collect();
        // The first items take longest.
        let slow = |n: &u64| {
            std::hint::black_box((0..(500 - n) * 50).fold(0, |a, b| a ^ std::hint::black_box(b)));
            n * 2
        };
        assert_eq!(super::map(&items, slow), items.iter().map(|n| n * 2).collect::<Vec<_>>());
        assert_eq!(super::map(&[] as &[u64], slow), Vec::<u64>::new());
    }
}
