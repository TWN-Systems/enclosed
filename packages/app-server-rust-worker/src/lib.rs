mod contract;
#[cfg(target_arch="wasm32")]
mod edge;
#[cfg(test)]
#[path = "tests/contract_boundaries.rs"]
mod contract_boundaries;
