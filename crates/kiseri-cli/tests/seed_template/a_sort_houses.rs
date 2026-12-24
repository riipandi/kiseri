// Runs in one transaction (ClickHouse has none), in file name order, every time `kiseri seed:run` runs.
// Write it to be safe to run again.

use kiseri::{QueryCreator, Result};

pub async fn seed(db: &QueryCreator) -> Result<()> {
    let _ = db;
    Ok(())
}
