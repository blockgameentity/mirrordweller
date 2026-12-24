use vrcx_0_store_fjall::FjallStore;

use crate::Error;

pub trait StepFn: Send + Sync {
    fn run(&self, store: &FjallStore) -> Result<(), Error>;
}

impl<F> StepFn for F
where
    F: Fn(&FjallStore) -> Result<(), Error> + Send + Sync,
{
    fn run(&self, store: &FjallStore) -> Result<(), Error> {
        self(store)
    }
}

pub struct Migration {
    pub version: i64,
    pub label: &'static str,
    pub steps: Vec<Box<dyn StepFn>>,
    pub verify: Option<Box<dyn StepFn>>,
}

impl Migration {
    pub fn new(version: i64, label: &'static str) -> Self {
        Self {
            version,
            label,
            steps: Vec::new(),
            verify: None,
        }
    }

    pub fn step<F>(mut self, run: F) -> Self
    where
        F: Fn(&FjallStore) -> Result<(), Error> + Send + Sync + 'static,
    {
        self.steps.push(Box::new(run));
        self
    }

    pub fn verify<F>(mut self, verify: F) -> Self
    where
        F: Fn(&FjallStore) -> Result<(), Error> + Send + Sync + 'static,
    {
        self.verify = Some(Box::new(verify));
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewStatus {
    Current,
    Pending,
    NewerSchema,
}

#[derive(Clone, Debug)]
pub struct PendingMigration {
    pub version: i64,
    pub label: &'static str,
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub status: PreviewStatus,
    pub current_version: i64,
    pub target_version: i64,
    pub pending: Vec<PendingMigration>,
}

#[derive(Clone, Debug)]
pub struct Report {
    pub from_version: i64,
    pub to_version: i64,
    pub applied: Vec<i64>,
}

pub trait ProgressSink: Sync {
    fn on_start(&self, _version: i64, _label: &str, _index: usize, _total: usize) {}
    fn on_finish(&self, _version: i64) {}
}

pub struct NoopProgress;

impl ProgressSink for NoopProgress {}
