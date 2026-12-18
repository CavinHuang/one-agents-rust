use std::collections::HashMap;
use std::sync::Arc;

use crate::drivers::codex::CodexDriver;
use crate::error::AgentError;
use crate::traits::{AgentDriver, AgentDriverKind};

/// Central registry of all enabled agent drivers.
/// Adding a new agent requires adding a module under `drivers/` and registering it here,
/// without creating a new Cargo crate.
#[derive(Default)]
pub struct AgentRegistry {
    drivers: HashMap<AgentDriverKind, Arc<dyn AgentDriver>>,
}

impl AgentRegistry {
    pub fn with_defaults() -> Self {
        let mut reg = Self::default();
        reg.register(Arc::new(CodexDriver::default()));
        reg
    }

    pub fn register(&mut self, driver: Arc<dyn AgentDriver>) {
        self.drivers.insert(driver.kind(), driver);
    }

    pub fn get(&self, kind: AgentDriverKind) -> Result<Arc<dyn AgentDriver>, AgentError> {
        self.drivers
            .get(&kind)
            .cloned()
            .ok_or_else(|| AgentError::DriverNotFound(kind.as_str().to_string()))
    }

    pub fn list_kinds(&self) -> Vec<AgentDriverKind> {
        self.drivers.keys().copied().collect()
    }
}
