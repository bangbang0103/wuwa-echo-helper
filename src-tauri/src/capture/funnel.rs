//! Three-layer funnel controller (PRD §2):
//! Layer 1: Foreground focus sleep
//! Layer 2: Read-only input trigger + 120-180ms UI settle debounce
//! Layer 3: `< 2ms` anchor dHash probe before dispatching to OCR

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use image::DynamicImage;

use crate::capture::dhash::AnchorProbe;
use crate::capture::win32::{FrameSource, InputEvent, InputTriggerSource, WindowMonitor};

/// Bounded FIFO frame queue that preserves short bursts (up to `capacity` frames)
/// while dropping only the oldest frame when full so OCR never accumulates unbounded backlog.
pub struct BoundedFrameQueue {
    inner: Mutex<(VecDeque<DynamicImage>, bool)>,
    cv: Condvar,
    capacity: usize,
}

impl BoundedFrameQueue {
    pub fn new(capacity: usize) -> Self {
        Self {
            inner: Mutex::new((VecDeque::with_capacity(capacity), false)),
            cv: Condvar::new(),
            capacity: capacity.max(1),
        }
    }

    pub fn push(&self, img: DynamicImage) -> bool {
        let mut guard = self.inner.lock().unwrap();
        if guard.1 {
            return false;
        }
        if guard.0.len() >= self.capacity {
            guard.0.pop_front();
        }
        guard.0.push_back(img);
        self.cv.notify_one();
        true
    }

    pub fn recv(&self) -> Option<DynamicImage> {
        let mut guard = self.inner.lock().unwrap();
        loop {
            if let Some(img) = guard.0.pop_front() {
                return Some(img);
            }
            if guard.1 {
                return None;
            }
            guard = self.cv.wait(guard).unwrap();
        }
    }

    pub fn close(&self) {
        let mut guard = self.inner.lock().unwrap();
        guard.1 = true;
        self.cv.notify_all();
    }
}

#[derive(Debug, Clone)]
pub struct FunnelConfig {
    pub debounce_ms: u64,
    pub dhash_threshold: u32,
    pub poll_interval_ms: u64,
    pub min_ocr_interval_ms: u64,
    /// Periodic visual dHash probe interval while game is foreground (0 = disabled).
    /// Ensures in-game clicks are detected even when UIPI/anti-cheat blocks `GetAsyncKeyState`.
    pub heartbeat_interval_ms: u64,
}

impl Default for FunnelConfig {
    fn default() -> Self {
        Self {
            debounce_ms: 150,
            dhash_threshold: 3,
            poll_interval_ms: 30,
            min_ocr_interval_ms: 600,
            heartbeat_interval_ms: 250,
        }
    }
}

#[derive(Debug)]
pub enum FunnelDecision {
    Sleeping,
    WaitingTrigger,
    Debouncing,
    SkippedUnchanged,
    RunOcr(DynamicImage),
}

pub struct FunnelController {
    config: FunnelConfig,
    probe: AnchorProbe,
    was_foreground: bool,
    pending_trigger_at: Option<Instant>,
    last_ocr_at: Option<Instant>,
    last_probe_at: Option<Instant>,
}

impl FunnelController {
    pub fn new(config: FunnelConfig) -> Self {
        let probe = AnchorProbe::new(config.dhash_threshold);
        Self {
            config,
            probe,
            was_foreground: false,
            pending_trigger_at: None,
            last_ocr_at: None,
            last_probe_at: None,
        }
    }

    /// Evaluates one tick of the three-layer funnel.
    pub fn step<M: WindowMonitor, T: InputTriggerSource, F: FrameSource>(
        &mut self,
        now: Instant,
        monitor: &M,
        trigger: &mut T,
        frames: &mut F,
    ) -> FunnelDecision {
        // Layer 1: Foreground sleep
        if !monitor.is_game_foreground() {
            if self.was_foreground {
                self.probe.reset();
            }
            self.was_foreground = false;
            self.pending_trigger_at = None;
            self.last_probe_at = None;
            return FunnelDecision::Sleeping;
        }
        if !self.was_foreground {
            self.was_foreground = true;
            self.probe.reset();
            // Automatically schedule one capture when returning to the game window.
            self.pending_trigger_at = Some(now);
        }

        // Layer 2: Read-only input trigger + debounce (with periodic visual heartbeat fallback)
        if matches!(trigger.poll_trigger(), InputEvent::TriggerActivity) {
            self.pending_trigger_at = Some(now);
            if self.config.debounce_ms > 0 {
                return FunnelDecision::Debouncing;
            }
        }

        let heartbeat_due = self.pending_trigger_at.is_none()
            && self.config.heartbeat_interval_ms > 0
            && self.last_probe_at.map_or(true, |last| {
                now.duration_since(last) >= Duration::from_millis(self.config.heartbeat_interval_ms)
            });

        if !heartbeat_due {
            let Some(trig_at) = self.pending_trigger_at else {
                return FunnelDecision::WaitingTrigger;
            };

            if now.duration_since(trig_at) < Duration::from_millis(self.config.debounce_ms) {
                return FunnelDecision::Debouncing;
            }
        }

        if let Some(last) = self.last_ocr_at {
            if self.config.min_ocr_interval_ms > 0
                && now.duration_since(last) < Duration::from_millis(self.config.min_ocr_interval_ms)
            {
                return FunnelDecision::Debouncing;
            }
        }

        self.pending_trigger_at = None;
        self.last_probe_at = Some(now);

        // Layer 3: Capture & < 2ms anchor dHash deduplication
        let Ok(Some(img)) = frames.capture_frame() else {
            return FunnelDecision::SkippedUnchanged;
        };

        if !self.probe.is_changed(&img) {
            return FunnelDecision::SkippedUnchanged;
        }

        self.last_ocr_at = Some(now);
        let title = monitor.foreground_title().unwrap_or_else(|| "-".into());
        crate::logging::log_info(
            "capture",
            &format!(
                "Layer-3 dHash changed, dispatching frame to OCR title=[{}] size={}x{}",
                title,
                img.width(),
                img.height()
            ),
        );
        FunnelDecision::RunOcr(img)
    }
}

/// Spawns a background three-layer funnel worker thread backed by a bounded queue (capacity 3).
/// Short bursts of rapid clicks are preserved in order; only when >3 frames back up is the oldest dropped.
pub fn spawn_funnel_worker<M, T, F>(
    config: FunnelConfig,
    monitor: M,
    mut trigger: T,
    mut frames: F,
) -> (Arc<BoundedFrameQueue>, Arc<AtomicBool>)
where
    M: WindowMonitor + 'static,
    T: InputTriggerSource + 'static,
    F: FrameSource + 'static,
{
    let queue = Arc::new(BoundedFrameQueue::new(3));
    let worker_q = Arc::clone(&queue);
    let stop = Arc::new(AtomicBool::new(false));
    let stop_flag = Arc::clone(&stop);

    std::thread::spawn(move || {
        let mut ctrl = FunnelController::new(config.clone());
        let sleep_dur = Duration::from_millis(config.poll_interval_ms.max(10));
        while !stop_flag.load(Ordering::Relaxed) {
            let now = Instant::now();
            if let FunnelDecision::RunOcr(img) = ctrl.step(now, &monitor, &mut trigger, &mut frames)
            {
                if !worker_q.push(img) {
                    break;
                }
            }
            std::thread::sleep(sleep_dur);
        }
        worker_q.close();
    });

    (queue, stop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::win32::ClientRect;
    use anyhow::Result;
    use image::{Rgba, RgbaImage};

    struct MockMonitor(bool);
    impl WindowMonitor for MockMonitor {
        fn is_game_foreground(&self) -> bool {
            self.0
        }
        fn foreground_title(&self) -> Option<String> {
            Some("鸣潮".into())
        }
        fn client_rect(&self) -> Option<ClientRect> {
            None
        }
    }

    struct MockTrigger(InputEvent);
    impl InputTriggerSource for MockTrigger {
        fn poll_trigger(&mut self) -> InputEvent {
            let ev = self.0;
            self.0 = InputEvent::None;
            ev
        }
    }

    struct MockFrames(Option<DynamicImage>);
    impl FrameSource for MockFrames {
        fn capture_frame(&mut self) -> Result<Option<DynamicImage>> {
            Ok(self.0.clone())
        }
    }

    fn grad_img(reverse: bool) -> DynamicImage {
        let mut buf = RgbaImage::new(160, 90);
        for y in 0..90u32 {
            for x in 0..160u32 {
                let v = if reverse {
                    255 - (x * 255 / 160) as u8
                } else {
                    (x * 255 / 160) as u8
                };
                buf.put_pixel(x, y, Rgba([v, v, v, 255]));
            }
        }
        DynamicImage::ImageRgba8(buf)
    }

    #[test]
    fn funnel_sleep_debounce_dedup_and_trigger() {
        let cfg = FunnelConfig {
            debounce_ms: 150,
            dhash_threshold: 6,
            poll_interval_ms: 30,
            min_ocr_interval_ms: 0,
            heartbeat_interval_ms: 0,
        };
        let mut ctrl = FunnelController::new(cfg);
        let t0 = Instant::now();

        let mut trig = MockTrigger(InputEvent::TriggerActivity);
        let mut frames = MockFrames(Some(grad_img(false)));

        // Layer 1: Not foreground -> Sleeping
        assert!(matches!(
            ctrl.step(t0, &MockMonitor(false), &mut trig, &mut frames),
            FunnelDecision::Sleeping
        ));

        // Layer 2: Foreground + trigger -> Debouncing
        trig.0 = InputEvent::TriggerActivity;
        assert!(matches!(
            ctrl.step(t0, &MockMonitor(true), &mut trig, &mut frames),
            FunnelDecision::Debouncing
        ));

        // Still inside 150ms debounce window
        assert!(matches!(
            ctrl.step(
                t0 + Duration::from_millis(80),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::Debouncing
        ));

        // Past 150ms -> RunOcr
        assert!(matches!(
            ctrl.step(
                t0 + Duration::from_millis(160),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::RunOcr(_)
        ));

        // Another trigger on identical frame -> SkippedUnchanged
        trig.0 = InputEvent::TriggerActivity;
        let t1 = t0 + Duration::from_millis(200);
        let _ = ctrl.step(t1, &MockMonitor(true), &mut trig, &mut frames);
        assert!(matches!(
            ctrl.step(
                t1 + Duration::from_millis(160),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::SkippedUnchanged
        ));
    }

    #[test]
    fn funnel_heartbeat_detects_in_game_change_without_input_events() {
        let cfg = FunnelConfig {
            debounce_ms: 80,
            dhash_threshold: 3,
            poll_interval_ms: 20,
            min_ocr_interval_ms: 150,
            heartbeat_interval_ms: 250,
        };
        let mut ctrl = FunnelController::new(cfg);
        let t0 = Instant::now();
        let mut trig = MockTrigger(InputEvent::None);
        let mut frames = MockFrames(Some(grad_img(false)));

        // Foreground entry schedules initial capture after debounce
        assert!(matches!(
            ctrl.step(t0, &MockMonitor(true), &mut trig, &mut frames),
            FunnelDecision::Debouncing
        ));
        assert!(matches!(
            ctrl.step(
                t0 + Duration::from_millis(90),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::RunOcr(_)
        ));

        // Screen changes inside the game without any InputEvent (simulating UIPI-blocked GetAsyncKeyState)
        frames.0 = Some(grad_img(true));
        // Before 250ms heartbeat -> WaitingTrigger
        assert!(matches!(
            ctrl.step(
                t0 + Duration::from_millis(200),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::WaitingTrigger
        ));
        // At >=250ms heartbeat -> automatically detects change and dispatches RunOcr
        assert!(matches!(
            ctrl.step(
                t0 + Duration::from_millis(350),
                &MockMonitor(true),
                &mut trig,
                &mut frames
            ),
            FunnelDecision::RunOcr(_)
        ));
    }

    #[test]
    fn bounded_frame_queue_drops_oldest_beyond_capacity() {
        let q = BoundedFrameQueue::new(3);
        q.push(DynamicImage::ImageRgba8(RgbaImage::new(10, 10)));
        q.push(DynamicImage::ImageRgba8(RgbaImage::new(20, 10)));
        q.push(DynamicImage::ImageRgba8(RgbaImage::new(30, 10)));
        q.push(DynamicImage::ImageRgba8(RgbaImage::new(40, 10)));
        q.close();

        assert_eq!(q.recv().unwrap().width(), 20);
        assert_eq!(q.recv().unwrap().width(), 30);
        assert_eq!(q.recv().unwrap().width(), 40);
        assert!(q.recv().is_none());
    }
}
