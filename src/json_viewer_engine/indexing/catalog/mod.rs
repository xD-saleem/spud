mod builder;
mod parallel;
mod skeleton;

pub use builder::{Builder, LineCounts};
pub use parallel::{Stage2Chunk, local_stage2};
pub use skeleton::{
    BigContainer, ContainerKind, INLINE_MAX_SPAN, LONG_LINE, LineCkpt, LongLine, OPEN_END,
    Skeleton, SkeletonDelta,
};

use crate::json_viewer_engine::storage::options::{Format, IndexConfig};
use crate::json_viewer_engine::syntax::diagnostics::CoreError;
use crate::json_viewer_engine::syntax::scanner::{
    self as scan, ChunkParity, ChunkTokens, ScanState,
};
use crossbeam_channel::{Receiver, Sender, bounded, unbounded};
use std::collections::BTreeMap;
use std::io::Read;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug)]
pub enum IndexEvent {
    Delta(SkeletonDelta),
    Failed(String),
}

struct Work {
    buf: Vec<u8>,
    toks: ChunkTokens,
    lines: LineCounts,
    stage2: Stage2Chunk,
}

enum Msg {
    PassA {
        k: usize,
        start: u64,
        work: Work,
        parity: ChunkParity,
    },
    PassB {
        k: usize,
        start: u64,
        work: Work,
        exit: ScanState,
    },
    ReaderDone {
        chunks: usize,
        bytes: u64,
    },
    ReaderError(std::io::Error),
    Panic(String),
}

fn panic_message(p: &(dyn std::any::Any + Send)) -> String {
    p.downcast_ref::<&str>()
        .map(|s| (*s).to_owned())
        .or_else(|| p.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "unknown panic".to_owned())
}

fn read_full<R: Read>(reader: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
    let mut filled = 0;
    while filled < buf.len() {
        let Some(dst) = buf.get_mut(filled..) else {
            break;
        };
        match reader.read(dst) {
            Ok(0) => break,
            Ok(n) => filled += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(filled)
}

fn reader_loop<R: Read>(
    mut reader: R,
    cfg: &IndexConfig,
    free: &Receiver<Work>,
    msgs: &Sender<Msg>,
    cancel: &AtomicBool,
) {
    let ndjson = cfg.format == Format::Ndjson;
    let mut k = 0usize;
    let mut offset = 0u64;
    let mut size = cfg.first_chunk_size.max(BOM.len());
    loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(mut work) = free.recv() else { return };
        work.buf.resize(size, 0);
        let n = match read_full(&mut reader, &mut work.buf) {
            Ok(n) => n,
            Err(e) => {
                let _ = msgs.send(Msg::ReaderError(e));
                return;
            }
        };
        work.buf.truncate(n);
        if k == 0 && has_bom(&work.buf) {
            if let Some(head) = work.buf.get_mut(..BOM.len()) {
                head.fill(b' ');
            }
        }
        if n == 0 {
            let _ = msgs.send(Msg::ReaderDone {
                chunks: k,
                bytes: offset,
            });
            return;
        }
        let tx = msgs.clone();
        let start = offset;
        crate::json_viewer_engine::indexing::workers::spawn(move || {
            let r = catch_unwind(AssertUnwindSafe(|| scan::pass_a(&work.buf, ndjson)));
            let _ = match r {
                Ok(parity) => tx.send(Msg::PassA {
                    k,
                    start,
                    work,
                    parity,
                }),
                Err(p) => tx.send(Msg::Panic(panic_message(p.as_ref()))),
            };
        });
        k += 1;
        offset += n as u64;
        size = cfg.chunk_size;
    }
}

pub fn index_stream<R: Read + Send>(
    reader: R,
    file_len: u64,
    cfg: &IndexConfig,
    cancel: &AtomicBool,
    mut sink: impl FnMut(SkeletonDelta),
) -> Result<Skeleton, CoreError> {
    cfg.validate()?;
    let ndjson = cfg.format == Format::Ndjson;
    let (msg_tx, msg_rx) = unbounded::<Msg>();
    std::thread::scope(|s| {
        let (free_tx, free_rx) = bounded::<Work>(cfg.in_flight);
        for _ in 0..cfg.in_flight {
            let work = Work {
                buf: Vec::with_capacity(cfg.chunk_size),
                toks: ChunkTokens {
                    positions: Vec::with_capacity(cfg.chunk_size / 3),
                    string_resets: Vec::new(),
                },
                lines: LineCounts::default(),
                stage2: Stage2Chunk::default(),
            };
            if free_tx.send(work).is_err() {
                return Err(CoreError::Internal("buffer pool initialization".into()));
            }
        }
        let reader_tx = msg_tx.clone();
        s.spawn(move || reader_loop(reader, cfg, &free_rx, &reader_tx, cancel));
        let b_tx = msg_tx;

        let mut builder = Builder::new(cfg, file_len);
        let mut state = ScanState::default();
        let mut pending_a: BTreeMap<usize, (u64, Work, ChunkParity)> = BTreeMap::new();
        let mut pending_b: BTreeMap<usize, (u64, Work, ScanState)> = BTreeMap::new();
        let (mut next_a, mut next_b) = (0usize, 0usize);
        let mut total_chunks: Option<usize> = None;
        let mut since_delta = 0u64;
        let mut first = true;

        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(CoreError::Cancelled);
            }
            if total_chunks == Some(next_b) {
                break;
            }
            let msg = match msg_rx.recv_timeout(std::time::Duration::from_millis(50)) {
                Ok(m) => m,
                Err(crossbeam_channel::RecvTimeoutError::Timeout) => continue,
                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                    return Err(CoreError::Internal("the indexer channel closed".into()));
                }
            };
            match msg {
                Msg::PassA {
                    k,
                    start,
                    work,
                    parity,
                } => {
                    pending_a.insert(k, (start, work, parity));
                    while let Some((start, mut work, parity)) = pending_a.remove(&next_a) {
                        let entry = state;
                        state = parity.apply(state);
                        let k = next_a;
                        let tx = b_tx.clone();
                        let stride = cfg.line_stride;
                        let task_cfg = cfg.clone();
                        crate::json_viewer_engine::indexing::workers::spawn(move || {
                            let r = catch_unwind(AssertUnwindSafe(|| {
                                work.toks.clear();
                                let exit = scan::tokenize(&work.buf, entry, ndjson, &mut work.toks);
                                LineCounts::compute(&work.buf, start, stride, &mut work.lines);
                                work.stage2 = local_stage2(&work.buf, start, &work.toks, &task_cfg);
                                exit
                            }));
                            let _ = match r {
                                Ok(exit) => tx.send(Msg::PassB {
                                    k,
                                    start,
                                    work,
                                    exit,
                                }),
                                Err(p) => tx.send(Msg::Panic(panic_message(p.as_ref()))),
                            };
                        });
                        next_a += 1;
                    }
                }
                Msg::PassB {
                    k,
                    start,
                    work,
                    exit,
                } => {
                    pending_b.insert(k, (start, work, exit));
                    while let Some((start, work, _exit)) = pending_b.remove(&next_b) {
                        builder.apply_stage2(
                            &work.buf,
                            start,
                            &work.toks,
                            &work.stage2,
                            &work.lines,
                        );
                        since_delta += work.buf.len() as u64;
                        let _ = free_tx.send(work);
                        next_b += 1;
                        if first || since_delta >= cfg.delta_bytes {
                            sink(builder.take_delta());
                            since_delta = 0;
                            first = false;
                        }
                    }
                }
                Msg::ReaderDone { chunks, bytes } => {
                    total_chunks = Some(chunks);
                    if bytes != file_len {
                        builder.set_file_len(bytes);
                    }
                }
                Msg::ReaderError(e) => return Err(CoreError::Io(e)),
                Msg::Panic(p) => return Err(CoreError::Internal(p)),
            }
        }
        builder.finish(state);
        sink(builder.take_delta());
        Ok(builder.into_skeleton())
    })
}

pub fn open_sequential(path: &Path) -> std::io::Result<std::fs::File> {
    std::fs::File::open(path)
}

pub struct IndexHandle {
    pub events: Receiver<IndexEvent>,
    cancel: Arc<AtomicBool>,
}

impl IndexHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Drop for IndexHandle {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub fn spawn_index_file(
    path: &Path,
    file_len: u64,
    cfg: IndexConfig,
    notify: impl Fn() + Send + 'static,
) -> Result<IndexHandle, CoreError> {
    cfg.validate()?;
    let file = open_sequential(path)?;
    let (tx, rx) = unbounded::<IndexEvent>();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel2 = Arc::clone(&cancel);
    std::thread::Builder::new()
        .name("jv-indexer".into())
        .spawn(move || {
            let tx2 = tx.clone();
            let r = catch_unwind(AssertUnwindSafe(|| {
                index_stream(file.take(file_len), file_len, &cfg, &cancel2, |d| {
                    let _ = tx2.send(IndexEvent::Delta(d));
                    notify();
                })
            }));
            match r {
                Ok(Ok(_)) | Ok(Err(CoreError::Cancelled)) => {}
                Ok(Err(e)) => {
                    let _ = tx.send(IndexEvent::Failed(e.to_string()));
                }
                Err(p) => {
                    let _ = tx.send(IndexEvent::Failed(panic_message(p.as_ref())));
                }
            }
            notify();
        })?;
    Ok(IndexHandle { events: rx, cancel })
}

#[cfg(test)]
mod pretty_tests;
#[cfg(test)]
pub(crate) mod tests;

pub const BOM: [u8; 3] = [0xEF, 0xBB, 0xBF];

pub fn has_bom(bytes: &[u8]) -> bool {
    bytes.starts_with(&BOM)
}
