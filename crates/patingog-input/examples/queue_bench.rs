use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use anyhow::Result;
use patingog_core::KeyAction;
use patingog_input::event_channel;

const EVENT_COUNT: usize = 1_000_000;
const QUEUE_CAPACITY: usize = 256;

fn main() -> Result<()> {
    let (sender, receiver) = event_channel(QUEUE_CAPACITY);
    let received = Arc::new(AtomicUsize::new(0));
    let consumer_count = Arc::clone(&received);

    let consumer = std::thread::spawn(move || {
        while receiver.recv().is_ok() {
            consumer_count.fetch_add(1, Ordering::Relaxed);
        }
    });

    let started = Instant::now();
    let mut accepted = 0_usize;
    let mut dropped = 0_usize;

    for index in 0..EVENT_COUNT {
        let action = if index % 2 == 0 {
            KeyAction::Press
        } else {
            KeyAction::Release
        };
        if sender.try_send(action).is_ok() {
            accepted += 1;
        } else {
            dropped += 1;
        }
    }

    drop(sender);
    consumer
        .join()
        .map_err(|_| anyhow::anyhow!("event consumer thread panicked"))?;

    let elapsed = started.elapsed();
    let delivered = received.load(Ordering::Acquire);
    let events_per_second = delivered as f64 / elapsed.as_secs_f64();

    println!("PATINGOG bounded input queue benchmark");
    println!("OS: {} ({})", std::env::consts::OS, std::env::consts::ARCH);
    println!("Queue capacity: {QUEUE_CAPACITY}");
    println!("Offered events: {EVENT_COUNT}");
    println!("Accepted by producer: {accepted}");
    println!("Dropped by full queue: {dropped}");
    println!("Delivered to consumer: {delivered}");
    println!("Elapsed: {:.3} ms", elapsed.as_secs_f64() * 1_000.0);
    println!("Consumer throughput: {:.0} events/s", events_per_second);

    anyhow::ensure!(
        accepted + dropped == EVENT_COUNT,
        "producer accounting mismatch"
    );
    anyhow::ensure!(delivered == accepted, "consumer delivery count mismatch");
    Ok(())
}
