//! A bounded channel from the worker thread to an async consumer. The producer is a plain thread
//! and blocks when the buffer is full; the consumer is a `Stream` that stores and wakes a `Waker`.
//! That is what keeps a large result set from piling up in memory: the worker stops reading rows
//! until the consumer pulls.

use std::collections::VecDeque;
use std::pin::Pin;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use futures_core::Stream;

use crate::sync::lock;

struct State<T> {
    queue: VecDeque<T>,
    capacity: usize,
    waker: Option<Waker>,
    sender_gone: bool,
    receiver_gone: bool,
}

struct Shared<T> {
    state: Mutex<State<T>>,
    /// Signals the producer that the queue has room or the receiver is gone.
    room: Condvar,
}

pub(crate) struct Sender<T>(Arc<Shared<T>>);

pub(crate) struct Receiver<T>(Arc<Shared<T>>);

/// A channel that holds at most `capacity` items (at least one).
pub(crate) fn bounded<T>(capacity: usize) -> (Sender<T>, Receiver<T>) {
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            queue: VecDeque::new(),
            capacity: capacity.max(1),
            waker: None,
            sender_gone: false,
            receiver_gone: false,
        }),
        room: Condvar::new(),
    });
    (Sender(Arc::clone(&shared)), Receiver(shared))
}

impl<T> Sender<T> {
    /// Blocks until there is room, then queues `item`. `Err` hands the item back when the
    /// receiver is gone, which tells the producer to stop.
    pub(crate) fn send(&self, item: T) -> Result<(), T> {
        let mut state = lock(&self.0.state);
        while state.queue.len() >= state.capacity && !state.receiver_gone {
            state = self.0.room.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        if state.receiver_gone {
            return Err(item);
        }
        state.queue.push_back(item);
        let waker = state.waker.take();
        drop(state);
        if let Some(waker) = waker {
            waker.wake();
        }
        Ok(())
    }
}

impl<T> Drop for Sender<T> {
    fn drop(&mut self) {
        let waker = {
            let mut state = lock(&self.0.state);
            state.sender_gone = true;
            state.waker.take()
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }
}

impl<T> Drop for Receiver<T> {
    fn drop(&mut self) {
        lock(&self.0.state).receiver_gone = true;
        self.0.room.notify_all();
    }
}

impl<T> Stream for Receiver<T> {
    type Item = T;

    fn poll_next(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
        let mut state = lock(&self.0.state);
        if let Some(item) = state.queue.pop_front() {
            drop(state);
            self.0.room.notify_one();
            Poll::Ready(Some(item))
        } else if state.sender_gone {
            Poll::Ready(None)
        } else {
            state.waker = Some(cx.waker().clone());
            Poll::Pending
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::task::Wake;
    use std::thread;
    use std::time::Duration;

    use super::*;

    struct Unpark(thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    fn next<T>(receiver: &mut Receiver<T>) -> Option<T> {
        let waker = Waker::from(Arc::new(Unpark(thread::current())));
        let mut cx = Context::from_waker(&waker);
        loop {
            match Pin::new(&mut *receiver).poll_next(&mut cx) {
                Poll::Ready(item) => return item,
                Poll::Pending => thread::park(),
            }
        }
    }

    #[test]
    fn delivers_in_order_then_ends() {
        let (tx, mut rx) = bounded(4);
        for n in 1..=3 {
            tx.send(n).unwrap();
        }
        drop(tx);
        assert_eq!(
            [next(&mut rx), next(&mut rx), next(&mut rx), next(&mut rx)],
            [Some(1), Some(2), Some(3), None]
        );
    }

    #[test]
    fn the_sender_blocks_when_full_until_the_receiver_pulls() {
        let (tx, mut rx) = bounded(2);
        let sent = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&sent);
        let producer = thread::spawn(move || {
            for n in 0..100 {
                tx.send(n).unwrap();
                counter.fetch_add(1, Ordering::SeqCst);
            }
        });
        thread::sleep(Duration::from_millis(100));
        assert_eq!(sent.load(Ordering::SeqCst), 2, "the producer ran past the capacity");
        assert_eq!(next(&mut rx), Some(0));
        thread::sleep(Duration::from_millis(100));
        assert_eq!(sent.load(Ordering::SeqCst), 3);
        let rest: Vec<_> = std::iter::from_fn(|| next(&mut rx)).collect();
        assert_eq!(rest.len(), 99);
        producer.join().unwrap();
    }

    #[test]
    fn dropping_the_receiver_unblocks_the_sender() {
        let (tx, rx) = bounded(1);
        tx.send(1).unwrap();
        let producer = thread::spawn(move || tx.send(2));
        thread::sleep(Duration::from_millis(50));
        drop(rx);
        assert_eq!(producer.join().unwrap(), Err(2));
    }

    #[test]
    fn the_receiver_wakes_when_an_item_arrives() {
        let (tx, mut rx) = bounded(1);
        let producer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            tx.send("Alohomora").unwrap();
        });
        assert_eq!(next(&mut rx), Some("Alohomora"));
        assert_eq!(next(&mut rx), None);
        producer.join().unwrap();
    }
}
