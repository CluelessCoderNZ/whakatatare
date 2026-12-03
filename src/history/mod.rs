use std::cmp::PartialEq;
use std::collections::HashMap;
use std::fmt::{Debug, Formatter};
use std::ops::{DerefMut, Range};
use std::sync::{Arc, Mutex};
use string_interner::StringInterner;
use string_interner::backend::BufferBackend;
use string_interner::symbol::SymbolU32;
use tracing::callsite::Identifier;
use tracing::field::{Field, Visit};
use tracing::level_filters::LevelFilter;
use tracing::subscriber::Interest;
use tracing::{Dispatch, Event, Metadata, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::{Context, Filter, SubscriberExt};

#[derive(Debug, Clone)]
pub enum HistoryLogConfig {
    CaptureMinimal,
    CaptureAllFields,
    CaptureFirstN(usize),
    CaptureFilteredRange(HashMap<FieldHandle, Range<usize>>)
}

impl Default for HistoryLogConfig {
    fn default() -> Self {
        Self::CaptureMinimal
    }
}

#[derive(Eq, PartialEq, Clone, Hash)]
pub struct FieldHandle {
    identifier: Identifier,
    field_index: usize
}

impl From<Field> for FieldHandle {
    fn from(value: Field) -> Self {
        Self {
            identifier: value.callsite(),
            field_index: value.index()
        }
    }
}

impl From<&Field> for FieldHandle {
    fn from(value: &Field) -> Self {
        Self {
            identifier: value.callsite(),
            field_index: value.index()
        }
    }
}

impl Debug for FieldHandle {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        self.identifier.0.metadata().fields().iter().nth(self.field_index).unwrap().name().fmt(f)
    }
}

#[derive(Clone)]
pub struct HistoryLog {
    callsites: HashMap<Identifier, &'static Metadata<'static>>,
    field_history: HashMap<FieldHandle, Vec<SymbolU32>>,
    field_data: StringInterner<BufferBackend<SymbolU32>>,
    config: HistoryLogConfig
}

impl HistoryLog {
    pub fn new(config: HistoryLogConfig) -> Self {
        Self {
            callsites: Default::default(),
            field_history: Default::default(),
            field_data: StringInterner::new(),
            config
        }
    }

    pub fn total_history_record_count(&self) -> usize {
        self.field_history
            .values()
            .map(|history| history.len())
            .sum()
    }

    pub fn get_unique_fields(&self) -> impl Iterator<Item = Field> {
        self.callsites
            .values()
            .flat_map(|metadata| metadata.fields())
    }

    pub fn get_value_records(&self, handle: &FieldHandle) -> Option<impl Iterator<Item = &str>> {
        let records = self.field_history.get(handle)?;
        let data = records
            .iter()
            .map(|symbol| unsafe {
                // SAFETY: We know the symbol is valid
                self.field_data.resolve_unchecked(*symbol)
            });

        Some(data)
    }

    pub fn get_value_record(&self, handle: &FieldHandle, n: usize) -> Option<&str> {
        self.field_history
            .get(handle)
            .and_then(|records| records.get(n))
            .map(|symbol| unsafe {
                // SAFETY: We know the symbol is valid
                self.field_data.resolve_unchecked(*symbol)
            })
    }

    pub fn get_value_record_count(&self, handle: &FieldHandle) -> Option<usize> {
        Some(self.field_history.get(handle)?.len())
    }

    pub fn get_value_records_indexed(&self, handle: &FieldHandle) -> Option<impl Iterator<Item = (usize, &str)>> {
        let start: usize = match &self.config {
            HistoryLogConfig::CaptureFilteredRange(filter) => {
                filter.get(&handle).map(|range| range.start).unwrap_or_default()
            },
            _ => 0
        };

        let data = self.get_value_records(handle)?
            .enumerate()
            .map(move |(index, field)| (start+index, field));

        Some(data)
    }
}

impl Debug for HistoryLog {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HistoryLog")
            .field("callsites", &self.callsites.len())
            .field("unique_fields", &self.get_unique_fields().map(|field| field.name()).collect::<Vec<_>>())
            .field("total_field_count", &self.total_history_record_count())
            .field("unique_data", &self.field_data.len())
            .field("config", &self.config)
            .finish()
    }
}

impl Visit for HistoryLog {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.field_history
            .entry(field.into())
            .or_default()
            .push(self.field_data.get_or_intern(format!("{:?}", value)));
    }
}

struct HistoryLogRecordLayer {
    pub log: Arc<Mutex<HistoryLog>>,
    capture_events: bool
}

impl HistoryLogRecordLayer {
    pub fn new(config: HistoryLogConfig) -> Self {
        let capture_events = match  config {
            HistoryLogConfig::CaptureMinimal => false,
            _ => true
        };

        Self {
            log: Arc::new(Mutex::new(HistoryLog::new(config))),
            capture_events
        }
    }
}

impl<S: Subscriber> Layer<S> for HistoryLogRecordLayer {
    fn on_event(&self, _event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut log = self.log.lock().expect("mutex poisoned");
        log.callsites.insert(_event.metadata().callsite(), _event.metadata());

        if !self.capture_events {
            // SAFETY: We are not meant to be able to do this and this api might
            // break in the future but right now global dispatchers can override
            // scoped dispatcher callsite interest so doing this here is the easiest.
            unsafe {
                _event.metadata().callsite().0.set_interest(Interest::never());
            }
            return;
        }

        _event.record(log.deref_mut());
    }
}

impl Drop for HistoryLogRecordLayer {
    fn drop(&mut self) {
        // Because we messed with them
        tracing::callsite::rebuild_interest_cache()
    }
}

struct HistoryLogFilterLayer {
    capture_min: Option<usize>,
    filter: HashMap<FieldHandle, Range<usize>>,
    field_count: Mutex<HashMap<FieldHandle, usize>>
}


impl HistoryLogFilterLayer {
    pub fn new(config: HistoryLogConfig) -> Option<Self> {
        match config {
            HistoryLogConfig::CaptureFilteredRange(filter) => {
                let field_count = HashMap::from_iter(filter.keys().map(|field| (field.clone(), 0)));
                Some(
                    Self {
                        capture_min: None,
                        filter,
                        field_count: Mutex::new(field_count)
                    }
                )
            },
            HistoryLogConfig::CaptureFirstN(count) => {
                Some(
                    Self {
                        capture_min: Some(count),
                        filter: HashMap::new(),
                        field_count: Mutex::new(HashMap::new())
                    }
                )
            },
            _ => return None
        }
    }

    fn increment_counts<I: IntoIterator<Item = FieldHandle>>(
        &self,
        fields: I
    ) -> Option<bool> {
        let mut field_count = self.field_count.lock().unwrap();

        let mut all_above_threshold = true;
        let mut matched_field = false;
        for handle in fields {
            let range = self.filter.get(&handle)
                .cloned()
                .or(self.capture_min.map(|min| 0..min));

            if let Some(range) = range {
                let count = field_count.entry(handle).or_default();

                matched_field |= range.contains(count);
                all_above_threshold &= *count >= range.end;
                *count += 1;
            }
        };

        if all_above_threshold {
            None
        } else {
            Some(matched_field)
        }
    }

    fn interested<I: IntoIterator<Item = FieldHandle>>(
        &self,
        fields: I
    ) -> bool {
        let field_count = self.field_count.lock().unwrap();

        let mut all_above_threshold = true;
        let mut matched_field = false;
        for handle in fields {
            let range = self.filter.get(&handle)
                .cloned()
                .or(self.capture_min.map(|min| 0..min));

            if let Some(range) = range {
                let count = field_count.get(&handle)
                    .cloned()
                    .unwrap_or_default();

                matched_field |= true;
                all_above_threshold &= count >= range.end;
            }
        }

        matched_field && !all_above_threshold
    }
}

impl<S: Subscriber>  Filter<S> for HistoryLogFilterLayer {
    fn enabled(&self, meta: &Metadata<'_>, cx: &Context<'_, S>) -> bool {
        match self.increment_counts(
            meta.fields().iter().map(|field| FieldHandle::from(&field)),
        ) {
            Some(enabled) => enabled,
            None => {
                // SAFETY: We are not meant to be able to do this and this api might
                // break in the future but right now global dispatchers can override
                // scoped dispatcher callsite interest so doing this here is the easiest.
                unsafe {
                    meta.callsite().0.set_interest(Interest::never());
                }

                false
            }
        }
    }

    fn callsite_enabled(&self, meta: &'static Metadata<'static>) -> Interest {
        let interest = self.interested(
            meta.fields().iter().map(|field| FieldHandle::from(&field))
        );

        if interest {
            Interest::sometimes()
        } else {
            Interest::never()
        }
    }
}

impl Drop for HistoryLogFilterLayer {
    fn drop(&mut self) {
        // Because we messed with them
        tracing::callsite::rebuild_interest_cache()
    }
}

impl HistoryLog {
    pub fn collect_history<F, O>(config: Option<HistoryLogConfig>, func: F) -> (O, Option<HistoryLog>)
        where F: FnOnce() -> O
    {
        let (dispatch, log_ref) = match config {
            Some(HistoryLogConfig::CaptureAllFields) => {
                let history_layer = HistoryLogRecordLayer::new(HistoryLogConfig::CaptureAllFields);
                let log_ref = history_layer.log.clone();

                (
                    Dispatch::new(tracing_subscriber::registry().with(history_layer)),
                    Some(log_ref)
                )
            },
            Some(config) => {
                let history_layer = HistoryLogRecordLayer::new(config.clone());
                let history_filter = HistoryLogFilterLayer::new(config);
                let log_ref = history_layer.log.clone();

                (
                    Dispatch::new(
                        tracing_subscriber::registry()
                        .with(history_layer.with_filter(history_filter))
                    ),
                    Some(log_ref)
                )
            },
            None => (Dispatch::none(), None)
        };

        let output = tracing::dispatcher::with_default(&dispatch, func);

        // We want to drop the history log reference
        drop(dispatch);

        let history = log_ref.map(|log_ref| {
            Arc::try_unwrap(log_ref)
                .expect("Multiple remaining reference to history log")
                .into_inner()
                .expect("Mutex was locked during deconstruction")
        });

        (output, history)
    }
}