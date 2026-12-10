use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

use malingwarna_core::{
    load_settings, AnalyzeOptions, HistogramData, ImageStats, LoadedImageBundle, PresetRecipe,
};

#[derive(Debug)]
pub struct CachedImage {
    pub bundle: LoadedImageBundle,
    pub stats: ImageStats,
    pub original_jpeg: Vec<u8>,
    pub thumb_jpeg: Vec<u8>,
}

#[derive(Debug)]
pub struct CachedHistogram {
    pub source_gen: u64,
    pub recipe: PresetRecipe,
    pub histogram: HistogramData,
}

pub struct AppState {
    pub reference: RwLock<Option<Arc<CachedImage>>>,
    pub target: RwLock<Option<Arc<CachedImage>>>,
    pub analyze_options: RwLock<AnalyzeOptions>,
    pub source_gen: AtomicU64,
    pub render_ticket: Arc<AtomicU64>,
    pub last_histogram: Mutex<Option<CachedHistogram>>,
    pub storage_lock: Mutex<()>,
}

impl AppState {
    pub fn init() -> Self {
        let mut opts = AnalyzeOptions::default();
        if let Ok(settings) = load_settings() {
            opts.group = settings.default_group;
            opts.skin_guard = settings.default_skin_guard;
            opts.raw_safe_wb = settings.default_raw_safe_wb;
            opts.lock_exposure = settings.default_lock_exposure;
        }
        Self {
            reference: RwLock::new(None),
            target: RwLock::new(None),
            analyze_options: RwLock::new(opts),
            source_gen: AtomicU64::new(1),
            render_ticket: Arc::new(AtomicU64::new(0)),
            last_histogram: Mutex::new(None),
            storage_lock: Mutex::new(()),
        }
    }

    pub fn bump_source_gen(&self) -> u64 {
        let next = self.source_gen.fetch_add(1, Ordering::AcqRel) + 1;
        self.render_ticket.fetch_add(1, Ordering::AcqRel);
        let mut guard = self
            .last_histogram
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = None;
        next
    }

    pub fn current_source_gen(&self) -> u64 {
        self.source_gen.load(Ordering::Acquire)
    }

    pub fn next_render_ticket(&self) -> u64 {
        self.render_ticket.fetch_add(1, Ordering::AcqRel) + 1
    }

    pub fn get_reference(&self) -> Option<Arc<CachedImage>> {
        self.reference
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn get_target(&self) -> Option<Arc<CachedImage>> {
        self.target
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Returns the active grading source: target image in Mode 2, or reference image in Mode 1.
    pub fn get_active_image(&self) -> Option<Arc<CachedImage>> {
        self.get_target().or_else(|| self.get_reference())
    }

    pub fn resolve_options(&self, incoming: Option<AnalyzeOptions>) -> AnalyzeOptions {
        if let Some(opts) = incoming {
            let mut guard = self
                .analyze_options
                .write()
                .unwrap_or_else(|e| e.into_inner());
            *guard = opts.clone();
            opts
        } else {
            self.analyze_options
                .read()
                .unwrap_or_else(|e| e.into_inner())
                .clone()
        }
    }
}
