//! Bridge from the services lane's typed BotsRepo (bots_repo.rs) to the
//! orchestration's Value-oriented BotsRepoPort. The typed repo owns file
//! locking, v3 validation and legacy migration; the orchestration keeps TS
//! field-name fidelity through serde_json::Value.

use serde_json::Value;

use crate::bots_repo::BotsRepo;

use super::BotsRepoPort;

fn to_string_err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

impl BotsRepoPort for BotsRepo {
    fn read_config(&self) -> Result<Value, String> {
        let cfg = BotsRepo::read_config(self).map_err(to_string_err)?;
        serde_json::to_value(cfg).map_err(to_string_err)
    }

    fn write_config(&self, config: Value) -> Result<Value, String> {
        let typed: crate::bots_types::BotsConfigFile =
            serde_json::from_value(config).map_err(to_string_err)?;
        let written = BotsRepo::write_config(self, &typed).map_err(to_string_err)?;
        serde_json::to_value(written).map_err(to_string_err)
    }

    fn read_state(&self) -> Result<Value, String> {
        let state = BotsRepo::read_state(self).map_err(to_string_err)?;
        serde_json::to_value(state).map_err(to_string_err)
    }

    fn write_state(&self, state: Value) -> Result<(), String> {
        let typed: crate::bots_types::BotsStateFile =
            serde_json::from_value(state).map_err(to_string_err)?;
        BotsRepo::write_state(self, &typed).map_err(to_string_err)?;
        Ok(())
    }

    fn update_context(
        &self,
        key: &str,
        update: &dyn Fn(Option<&Value>) -> Option<Value>,
    ) -> Result<Option<Value>, String> {
        // The typed closure returns Option<BotState>; a conversion failure
        // leaves the entry unchanged and surfaces through the cell.
        let failed = std::cell::RefCell::new(None::<String>);
        let result = BotsRepo::update_context(self, key, |current| {
            let current_value = match current.map(serde_json::to_value).transpose() {
                Ok(v) => v,
                Err(e) => {
                    *failed.borrow_mut() = Some(e.to_string());
                    return current.cloned();
                }
            };
            match update(current_value.as_ref())
                .map(serde_json::from_value::<crate::bots_types::BotState>)
                .transpose()
            {
                Ok(r) => r,
                Err(e) => {
                    *failed.borrow_mut() = Some(e.to_string());
                    current.cloned()
                }
            }
        });
        if let Some(e) = failed.into_inner() {
            return Err(e);
        }
        let updated = result.map_err(to_string_err)?;
        updated.map(|u| serde_json::to_value(u).map_err(to_string_err)).transpose()
    }
}
