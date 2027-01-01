//! Diagnosis (PS2RT_TRACE_COST): what the longest pictures spent their time on. Costs nothing otherwise.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
#[derive(Clone, Copy)]
pub enum On { Ee, Vu, File, Sound, Room, Results, Card, Pipeline, Memory }
pub const NAMES: [&str; 9] = ["code of the main processor", "code of the vector units", "files", "sound driver", "room in a queue", "results of a queue", "graphics card", "pipelines", "graphics memory"];
static WATCHED: AtomicBool = AtomicBool::new(false);
static SPENT: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];
pub struct Span(On, i64);
impl Drop for Span { fn drop(&mut self) { SPENT[self.0 as usize].fetch_add((crate::sys::now() - self.1) as u64, Relaxed); } }
pub fn watch() { WATCHED.store(true, Relaxed); }
/// Counts the time until what it gives is dropped, on any thread.
#[inline]
pub fn on(w: On) -> Option<Span> { WATCHED.load(Relaxed).then(|| Span(w, crate::sys::now())) }
/// Microseconds since the last call.
pub fn take() -> [u32; 9] { std::array::from_fn(|i| (SPENT[i].swap(0, Relaxed) / 1000) as u32) }
/// Processor time of each thread so far, in nanoseconds, where the system tells it as files.
pub fn threads() -> std::collections::BTreeMap<String, u64> {
    let mut all = std::collections::BTreeMap::new(); for t in std::fs::read_dir("/proc/self/task").into_iter().flatten().flatten() { let read = |n: &str| std::fs::read_to_string(t.path().join(n)).unwrap_or_default(); if let Some(n) = read("schedstat").split(' ').next().and_then(|n| n.parse::<u64>().ok()) { *all.entry(read("comm").trim().into()).or_default() += n; } } all
}
